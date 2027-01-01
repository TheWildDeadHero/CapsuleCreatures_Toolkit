/// @file
/// See script_lexer.h.
#include "scripts/script_lexer.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <charconv>
#include <limits>
#include <optional>

#include "json/json_text.h"
#include "scripts/script_error.h"
#include "text.h"

namespace jasper::script_lexer
{

namespace
{

constexpr std::array<std::string_view, 15> kLongSymbols = {"->", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=",
                                                           "|=", "&=", "&&", "||", ".."};
constexpr std::string_view kSymbols = "{}()[];,:=<>!";
constexpr std::string_view kBlanks = " \t\r\n";
constexpr std::string_view kCommentEnd = "*/";
constexpr size_t kLongSymbol = 2;
constexpr size_t kHexPrefix = 2;
constexpr int kHex = 16;

bool starts_name(char letter)
{
   return letter == '_' || std::isalpha(static_cast<unsigned char>(letter)) != 0;
}

bool is_digit(char letter)
{
   return letter >= '0' && letter <= '9';
}

bool is_hex_digit(char letter)
{
   return std::isxdigit(static_cast<unsigned char>(letter)) != 0;
}

bool continues_name(char letter)
{
   return starts_name(letter) || is_digit(letter);
}

bool continues_reference(char letter)
{
   return continues_name(letter) || letter == '.' || letter == '\'' || letter == '-';
}

bool is_blank(char letter)
{
   return kBlanks.find(letter) != std::string_view::npos;
}

/// Walks through a source, byte by byte: everything the language gives a meaning is ASCII.
class Lexer
{
public:
   Lexer(std::string_view source, const std::string& file, const std::set<std::string>& keywords)
      : source_(source), file_(file), keywords_(keywords)
   {
   }

   std::vector<ScriptToken> run()
   {
      std::vector<ScriptToken> tokens;

      while (at_ < source_.size())
      {
         Found found = next();

         if (found.kind)
         {
            tokens.push_back({*found.kind, std::move(found.text), line_, column()});
         }

         for (size_t i = at_; i < found.end; i++)
         {
            if (source_[i] == '\n')
            {
               line_++;
               line_start_ = i + 1;
            }
         }

         at_ = found.end;
      }

      tokens.push_back({ScriptToken::Kind::End, "", line_, column()});
      return tokens;
   }

private:
   using Kind = ScriptToken::Kind;

   /// What starts at a place: nothing for spaces and comments.
   struct Found
   {
      std::optional<Kind> kind;
      std::string text;
      size_t end;
   };

   int column() const
   {
      return static_cast<int>(character_count(source_.substr(line_start_, at_ - line_start_))) + 1;
   }

   [[noreturn]] void refuse(const std::string& reason) const
   {
      throw ScriptError(reason, {file_, line_, column()});
   }

   /// A byte of the source, or 0 past its end.
   char byte(size_t index) const
   {
      return index < source_.size() ? source_[index] : '\0';
   }

   std::string text(size_t from, size_t to) const
   {
      return std::string(source_.substr(from, to - from));
   }

   /// The first place from one on whose byte does not fit.
   template <typename Fits>
   size_t end_of(size_t from, Fits fits) const
   {
      auto first = source_.begin() + static_cast<ptrdiff_t>(std::min(from, source_.size()));
      return static_cast<size_t>(std::find_if_not(first, source_.end(), fits) - source_.begin());
   }

   Found next() const
   {
      char first = byte(at_);

      if (std::optional<size_t> end = blank_end())
      {
         return {std::nullopt, "", *end};
      }

      if (first == '"')
      {
         if (std::optional<size_t> end = quote_end(at_))
         {
            return {Kind::Text, unescaped(at_ + 1, *end - 1), *end};
         }
      }

      if (starts_name(first))
      {
         return name();
      }

      if (std::optional<size_t> end = number_end())
      {
         return {Kind::Number, text(at_, *end), *end};
      }

      std::string_view symbol = source_.substr(at_, kLongSymbol);

      if (std::ranges::find(kLongSymbols, symbol) != kLongSymbols.end())
      {
         return {Kind::Symbol, std::string(symbol), at_ + kLongSymbol};
      }

      if (kSymbols.find(first) == std::string_view::npos)
      {
         refuse("unexpected character " + json::repr(first_characters(source_.substr(at_), 1)));
      }

      return {Kind::Symbol, std::string(1, first), at_ + 1};
   }

   /// A name, or a reference such as "text:hello".
   Found name() const
   {
      size_t end = end_of(at_, continues_name);
      std::string name = text(at_, end);

      if (!keywords_.contains(name) && byte(end) == ':')
      {
         size_t start = end + 1;

         if (std::optional<size_t> rest_end = reference_end(start))
         {
            std::string rest = byte(start) == '"' ? unescaped(start + 1, *rest_end - 1) : text(start, *rest_end);
            return {Kind::Reference, name + ":" + rest, *rest_end};
         }
      }

      return {Kind::Name, name, end};
   }

   /// The end of the spaces or the comment that starts here, or nothing.
   std::optional<size_t> blank_end() const
   {
      if (is_blank(byte(at_)))
      {
         return end_of(at_, is_blank);
      }

      if (byte(at_) != '/')
      {
         return std::nullopt;
      }

      if (byte(at_ + 1) == '/')
      {
         return end_of(at_, [](char letter) { return letter != '\n'; });
      }

      if (byte(at_ + 1) == '*')
      {
         size_t close = source_.find(kCommentEnd, at_ + kCommentEnd.size());
         return close != std::string_view::npos ? std::optional(close + kCommentEnd.size()) : std::nullopt;
      }

      return std::nullopt;
   }

   /// The end of a quoted text that starts at a place, or nothing when its line ends first.
   std::optional<size_t> quote_end(size_t start) const
   {
      for (size_t i = start + 1; i < source_.size() && source_[i] != '\n'; i++)
      {
         if (source_[i] == '"')
         {
            return i + 1;
         }

         // A backslash takes any character with it, also a line's end.
         i += source_[i] == '\\' ? 1 : 0;
      }

      return std::nullopt;
   }

   /// The end of a reference's name, or nothing when none starts at a place.
   std::optional<size_t> reference_end(size_t start) const
   {
      if (byte(start) == '"')
      {
         return quote_end(start);
      }

      if (!continues_name(byte(start)))
      {
         return std::nullopt;
      }

      size_t end = end_of(start, continues_reference);
      return keywords_.contains(text(start, end)) ? std::nullopt : std::optional(end);
   }

   std::optional<size_t> number_end() const
   {
      size_t first = byte(at_) == '-' ? at_ + 1 : at_;

      if (!is_digit(byte(first)))
      {
         return std::nullopt;
      }

      if (byte(first) == '0' && (byte(first + 1) == 'x' || byte(first + 1) == 'X'))
      {
         size_t digits = first + kHexPrefix;
         size_t end = end_of(digits, is_hex_digit);

         if (end > digits)
         {
            return end;
         }
      }

      return end_of(first, is_digit);
   }

   /// The characters of a quoted text, with its escapes replaced.
   std::string unescaped(size_t from, size_t to) const
   {
      std::string output;

      for (size_t i = from; i < to; i++)
      {
         if (source_[i] != '\\')
         {
            output += source_[i];
            continue;
         }

         char escaped = source_[++i];

         if (escaped == 'n')
         {
            output += '\n';
         }
         else if (escaped == '"' || escaped == '\\')
         {
            output += escaped;
         }
         else
         {
            refuse(message("unknown escape \\", first_characters(source_.substr(i), 1), " in a string"));
         }
      }

      return output;
   }

   std::string_view source_;
   const std::string& file_;
   const std::set<std::string>& keywords_;
   size_t at_ = 0;
   int line_ = 1;
   size_t line_start_ = 0;
};

} // namespace

std::vector<ScriptToken> tokens(std::string_view source, const std::string& file, const std::set<std::string>& keywords)
{
   return Lexer(source, file, keywords).run();
}

int64_t value_of(const std::string& token)
{
   constexpr int kDecimal = 10;
   constexpr int64_t kTooLarge = std::numeric_limits<int64_t>::max();
   std::string_view digits = token;
   bool is_negative = digits.starts_with('-');
   digits.remove_prefix(is_negative ? 1 : 0);
   bool is_hex = digits.starts_with("0x") || digits.starts_with("0X");
   digits.remove_prefix(is_hex ? kHexPrefix : 0);

   int64_t value = 0;
   auto [end, problem] = std::from_chars(digits.data(), digits.data() + digits.size(), value, is_hex ? kHex : kDecimal);
   value = problem == std::errc() ? value : kTooLarge;
   return is_negative ? -value : value;
}

} // namespace jasper::script_lexer
