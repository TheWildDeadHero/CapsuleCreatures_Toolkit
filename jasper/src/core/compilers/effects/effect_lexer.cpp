/// @file
/// See effect_lexer.h.
#include "compilers/effects/effect_lexer.h"

#include <algorithm>

#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::effects
{

namespace
{

constexpr char kQuote = '"';
constexpr char kBackslash = '\\';
constexpr std::string_view kBlanks = " \t\r\n";
constexpr std::string_view kDigits = "0123456789";
constexpr std::string_view kHexDigits = "0123456789abcdefABCDEF";
constexpr std::string_view kNameLetters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_0123456789";
constexpr std::string_view kSymbols = "{}()[];,.=<>+-*/%";

/// Symbols of two characters; they go before the ones of one.
constexpr std::string_view kPairs[] = {"<<", ">>", "==", "!=", "<=", ">=", "+=", "-="};

bool has(std::string_view letters, char letter)
{
   return letters.find(letter) != std::string_view::npos;
}

class Lexer
{
public:
   Lexer(const std::string& text, const std::string& file) :
      text_(text),
      file_(file)
   {
   }

   std::vector<Token> run()
   {
      while (at_ < text_.size())
      {
         if (has(kBlanks, text_[at_]))
         {
            skip_blanks();
            continue;
         }

         read_token();
      }

      tokens_.push_back({.kind = Token::Kind::End, .text = "", .position = here()});
      return std::move(tokens_);
   }

private:
   Position here() const
   {
      std::string_view line = std::string_view(text_).substr(line_start_, at_ - line_start_);
      return {line_, static_cast<int>(character_count(line)) + 1};
   }

   char peek(size_t ahead) const
   {
      return at_ + ahead < text_.size() ? text_[at_ + ahead] : '\0';
   }

   /// Where a run of some characters ends.
   size_t end_of(std::string_view letters, size_t from) const
   {
      return std::min(text_.size(), text_.find_first_not_of(letters, from));
   }

   void skip_blanks()
   {
      for (; at_ < text_.size() && has(kBlanks, text_[at_]); at_++)
      {
         if (text_[at_] == '\n')
         {
            line_++;
            line_start_ = at_ + 1;
         }
      }
   }

   void add(Token::Kind kind, size_t end)
   {
      tokens_.push_back({.kind = kind, .text = text_.substr(at_, end - at_), .position = here()});
      last_line_ = line_;
      at_ = end;
   }

   void read_token()
   {
      char first = text_[at_];

      if (first == '#')
      {
         read_comment();
      }
      else if (first == kQuote)
      {
         read_text();
      }
      else if (has(kDigits, first))
      {
         read_number();
      }
      else if (has(kNameLetters, first))
      {
         add(Token::Kind::Name, end_of(kNameLetters, at_));
      }
      else
      {
         read_symbol();
      }
   }

   void read_comment()
   {
      size_t end = std::min(text_.size(), text_.find('\n', at_));
      bool has_blank = at_ + 1 < end && text_[at_ + 1] == ' ';
      size_t start = at_ + (has_blank ? 1 : 0) + 1;
      CodePoints points = code_points(std::string_view(text_).substr(start, end - start));

      while (!points.empty() && single_spaced(text_of({points.back()})).empty())
      {
         points.pop_back();
      }

      tokens_.push_back({.kind = Token::Kind::Comment,
                         .text = text_of(points),
                         .position = here(),
                         .is_trailing = last_line_ == line_});
      at_ = end;
   }

   void read_text()
   {
      std::string found;
      size_t end = at_ + 1;
      std::string unknown;

      for (; end < text_.size() && text_[end] != kQuote && text_[end] != '\n'; end++)
      {
         if (text_[end] != kBackslash)
         {
            found.push_back(text_[end]);
            continue;
         }

         end++;

         if (end == text_.size() || text_[end] == '\n')
         {
            break;
         }

         char letter = text_[end];

         if (letter == 'n' || letter == kQuote || letter == kBackslash)
         {
            found.push_back(letter == 'n' ? '\n' : letter);
         }
         else if (unknown.empty())
         {
            unknown = character_at(end);
         }
      }

      if (end >= text_.size() || text_[end] != kQuote)
      {
         refuse();
      }

      if (!unknown.empty())
      {
         throw EffectError(message("unknown escape \\", unknown, " in a string"), file_, here());
      }

      tokens_.push_back({.kind = Token::Kind::Text, .text = found, .position = here()});
      last_line_ = line_;
      at_ = end + 1;
   }

   void read_number()
   {
      constexpr size_t kPrefix = 2;
      size_t end = end_of(kDigits, at_);

      if (end + 1 < text_.size() && text_[end] == '.' && has(kDigits, text_[end + 1]))
      {
         add(Token::Kind::Decimal, end_of(kDigits, end + 1));
         return;
      }

      bool is_hex = text_[at_] == '0' && (peek(1) == 'x' || peek(1) == 'X') && at_ + kPrefix < text_.size() &&
         has(kHexDigits, peek(kPrefix));
      add(Token::Kind::Number, is_hex ? end_of(kHexDigits, at_ + kPrefix) : end);
   }

   void read_symbol()
   {
      std::string_view rest = std::string_view(text_).substr(at_);
      auto is_next = [&](std::string_view pair) { return rest.starts_with(pair); };

      if (auto pair = std::ranges::find_if(kPairs, is_next); pair != std::end(kPairs))
      {
         add(Token::Kind::Symbol, at_ + pair->size());
      }
      else if (has(kSymbols, text_[at_]))
      {
         add(Token::Kind::Symbol, at_ + 1);
      }
      else
      {
         refuse();
      }
   }

   std::string character_at(size_t at) const
   {
      return first_characters(std::string_view(text_).substr(at), 1);
   }

   [[noreturn]] void refuse() const
   {
      throw EffectError("unexpected character " + json::repr(character_at(at_)), file_, here());
   }

   const std::string& text_;
   const std::string& file_;
   std::vector<Token> tokens_;
   size_t at_ = 0;
   int line_ = 1;
   size_t line_start_ = 0;
   int last_line_ = 0;   ///< The line of the last token that is no comment.
};

} // namespace

bool Token::is_symbol(std::string_view symbol) const
{
   return kind == Kind::Symbol && text == symbol;
}

bool Token::is_word(std::string_view word) const
{
   return kind == Kind::Name && text == word;
}

std::vector<Token> tokens_of(const std::string& text, const std::string& file)
{
   return Lexer(text, file).run();
}

} // namespace jasper::effects
