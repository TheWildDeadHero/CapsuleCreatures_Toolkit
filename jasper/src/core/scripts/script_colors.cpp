/// @file
/// See script_colors.h.
#include "scripts/script_colors.h"

#include <algorithm>

#include "scripts/script_characters.h"

namespace jasper
{

namespace
{

using script_characters::is_digit;
using script_characters::is_foreign;
using script_characters::is_word_part;
using script_characters::is_word_start;

const std::set<std::string, std::less<>> kTypes = {"u8",  "u16", "u32", "permanent", "daily", "area",
                                                   "map", "yes", "no",  "true",      "false"};

constexpr std::string_view kLineComment = "//";
constexpr std::string_view kBlockComment = "/*";
constexpr std::string_view kCommentEnd = "*/";

/// Whether a character belongs to a word, letters outside ASCII included.
bool is_in_word(char c)
{
   return is_word_part(c) || is_foreign(c);
}

bool is_hex_digit(char c)
{
   return is_digit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
}

/// How far the characters from a place that fulfil a condition reach.
template <typename Condition>
size_t end_of(std::string_view source, size_t start, Condition is_in)
{
   size_t at = start;

   while (at < source.size() && is_in(source[at]))
   {
      at++;
   }

   return at;
}

/// The length of a quoted text at a place, or 0 when none is closed on its line.
size_t text_length(std::string_view source, size_t start)
{
   if (start >= source.size() || source[start] != '"')
   {
      return 0;
   }

   for (size_t at = start + 1; at < source.size() && source[at] != '\n'; at++)
   {
      if (source[at] == '"')
      {
         return at + 1 - start;
      }

      // A backslash takes the next character with it, but no line end.
      at += source[at] == '\\' && at + 1 < source.size() && source[at + 1] != '\n' ? 1 : 0;
   }

   return 0;
}

size_t comment_length(std::string_view source, size_t start)
{
   std::string_view rest = source.substr(start);

   if (rest.starts_with(kLineComment))
   {
      return std::min(rest.find('\n'), rest.size());
   }

   if (rest.starts_with(kBlockComment))
   {
      size_t end = rest.find(kCommentEnd, kBlockComment.size());
      return end == std::string_view::npos ? rest.size() : end + kCommentEnd.size();
   }

   return 0;
}

/// The length of a number at a place, with its sign, or 0.
size_t number_length(std::string_view source, size_t start)
{
   constexpr size_t kHexMark = 2;
   size_t digits = start + (source[start] == '-' ? 1 : 0);

   if (digits >= source.size() || !is_digit(source[digits]) || (digits > 0 && is_in_word(source[digits - 1])))
   {
      return 0;
   }

   std::string_view rest = source.substr(digits);
   bool is_hex = rest.starts_with("0x") || rest.starts_with("0X");
   size_t end = is_hex ? end_of(source, digits + kHexMark, is_hex_digit) : end_of(source, digits, is_digit);
   bool is_whole = (!is_hex || end > digits + kHexMark) && (end == source.size() || !is_in_word(source[end]));
   return is_whole ? end - start : 0;
}

} // namespace

ScriptColors::ScriptColors(const ScriptWords& words, const ScriptLanguage& language)
   : keywords_(words.keywords()),
     reserved_(language.keywords)
{
}

std::optional<ScriptColors::SpanKind> ScriptColors::kind_of(const std::string& word) const
{
   return kTypes.contains(word)       ? std::optional(SpanKind::Type)
          : keywords_.contains(word) ? std::optional(SpanKind::Keyword)
                                     : std::nullopt;
}

ScriptColors::Part ScriptColors::word_at(std::string_view source, size_t start) const
{
   size_t end = end_of(source, start, is_word_part);
   std::string word(source.substr(start, end - start));

   if (end >= source.size() || source[end] != ':')
   {
      return {end - start, kind_of(word)};
   }

   size_t asset = end + 1;
   size_t asset_end = asset + text_length(source, asset);

   if (asset_end == asset && asset < source.size() && is_word_part(source[asset]))
   {
      asset_end = end_of(source, asset, [](char c) { return is_word_part(c) || c == '.' || c == '\'' || c == '-'; });
   }

   // Next to a word of the language the colon stands alone: "flag seen:daily".
   bool is_reference = asset_end > asset && !reserved_.contains(word) &&
                       !reserved_.contains(std::string(source.substr(asset, asset_end - asset)));
   return is_reference ? Part{asset_end - start, SpanKind::Reference} : Part{end - start, kind_of(word)};
}

std::optional<ScriptColors::Part> ScriptColors::part_at(std::string_view source, size_t start) const
{
   if (size_t length = comment_length(source, start))
   {
      return Part{length, SpanKind::Comment};
   }

   if (size_t length = text_length(source, start))
   {
      return Part{length, SpanKind::Text};
   }

   if (size_t length = number_length(source, start))
   {
      return Part{length, SpanKind::Number};
   }

   return is_word_start(source[start]) ? std::optional(word_at(source, start)) : std::nullopt;
}

std::vector<CodeNode::Span> ScriptColors::spans(const std::string& source) const
{
   std::vector<CodeNode::Span> found;
   size_t at = 0;

   while (at < source.size())
   {
      std::optional<Part> part = part_at(source, at);

      if (part && part->kind)
      {
         found.push_back({at, part->length, *part->kind});
      }

      at += part ? part->length : 1;
   }

   return found;
}

} // namespace jasper
