/// @file
/// See script_uses.h.
#include "scripts/script_uses.h"

#include <optional>

#include "scripts/script_characters.h"

namespace jasper::script_uses
{

namespace
{

/// Tokens from a declaration's first word to the "{" or "(" after its name.
constexpr size_t kHeadLength = 2;

/// Follows the braces of a source: which script a token is in, and whether it is in parentheses that hold no uses.
class Surroundings
{
public:
   void take(const std::string& symbol, const std::string& before, const std::string& head)
   {
      if (symbol == "{")
      {
         script_depth_ = !script_depth_ && head == "script" ? std::optional(depth_) : script_depth_;
         depth_++;
      }
      else if (symbol == "}")
      {
         depth_--;
         script_depth_ = script_depth_ == depth_ ? std::nullopt : script_depth_;
      }
      else if (symbol == "(" && (before == "game" || (!script_depth_ && head == "native")))
      {
         is_skipped_ = true;
      }
      else if (symbol == ")")
      {
         is_skipped_ = false;
      }
   }

   bool is_skipped() const
   {
      return is_skipped_;
   }

private:
   int depth_ = 0;
   std::optional<int> script_depth_;
   bool is_skipped_ = false;
};

} // namespace

std::vector<size_t> places_of(const std::string& name, const std::vector<ScriptToken>& tokens)
{
   std::vector<size_t> places;
   Surroundings surroundings;

   for (size_t i = 0; i < tokens.size(); i++)
   {
      const ScriptToken& token = tokens[i];
      std::string before = i > 0 ? tokens[i - 1].text : "";
      std::string head = i >= kHeadLength ? tokens[i - kHeadLength].text : "";

      if (token.kind == ScriptToken::Kind::Symbol)
      {
         surroundings.take(token.text, before, head);
         continue;
      }

      bool is_use = token.kind == ScriptToken::Kind::Name && token.text == name && !surroundings.is_skipped() &&
                    before != "goto" && before != "map_scripts";
      bool is_label = i + 1 < tokens.size() && tokens[i + 1].text == ":" &&
                      (i == 0 || before == ";" || before == "{" || before == "}");

      if (is_use && !is_label)
      {
         places.push_back(i);
      }
   }

   return places;
}

Places::Places(const std::string& source) : source_(source), lines_({0})
{
   for (size_t i = 0; i < source.size(); i++)
   {
      if (source[i] == '\n')
      {
         lines_.push_back(i + 1);
      }
   }
}

size_t Places::of(const ScriptToken& token) const
{
   size_t at = lines_[static_cast<size_t>(token.line) - 1];

   for (int column = 1; column < token.column; column++)
   {
      do
      {
         at++;
      }
      while (at < source_.size() && script_characters::is_continuation(source_[at]));
   }

   return at;
}

std::string replaced(const std::vector<ScriptToken>& tokens, const std::string& old_text, const std::string& text,
                     const std::string& source)
{
   Places places(source);
   std::string made;
   size_t end = 0;

   for (const ScriptToken& token : tokens)
   {
      size_t start = places.of(token);
      made.append(source, end, start - end);
      made.append(text);
      end = start + old_text.size();
   }

   return made.append(source, end);
}

} // namespace jasper::script_uses
