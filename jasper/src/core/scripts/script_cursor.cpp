/// @file
/// See script_cursor.h.
#include "scripts/script_cursor.h"

#include <algorithm>
#include <array>

#include "scripts/script_characters.h"
#include "text.h"

namespace jasper
{

namespace
{

using script_characters::is_continuation;
using script_characters::is_digit;
using script_characters::is_space;
using script_characters::is_word_part;

constexpr std::array<std::string_view, 9> kOperators = {"->", "==", "!=", "<=", ">=", "&&", "||", "+=", "-="};
constexpr size_t kOperatorLength = 2;

constexpr std::string_view kLineComment = "//";
constexpr std::string_view kBlockComment = "/*";
constexpr std::string_view kCommentEnd = "*/";

/// The kind of the block that opens after some words.
ScriptCursor::Block opened_by(const std::vector<std::string>& words, ScriptCursor::Block outer)
{
   using Block = ScriptCursor::Block;
   std::string first = words.empty() ? "" : words.front();

   if (first == "route" || (outer == Block::Top && first == "movement"))
   {
      return Block::Route;
   }

   if (outer != Block::Top)
   {
      return outer;
   }

   return first == "map_scripts" ? Block::MapScripts
          : first == "mart"      ? Block::Mart
          : first == "script"    ? Block::Script
                                 : Block::Top;
}

/// Where a quoted text ends: after its closing quote, or at the end.
size_t end_of_text(std::string_view text, size_t start)
{
   constexpr size_t kEscaped = 2;
   size_t at = start + 1;

   while (at < text.size() && text[at] != '"')
   {
      // A backslash takes the next character with it.
      at += text[at] == '\\' ? kEscaped : 1;
   }

   return std::min(at + 1, text.size());
}

} // namespace

ScriptCursor::ScriptCursor(std::string_view text)
{
   std::vector<Block> blocks;
   bool ends_with_word = false;
   size_t at = 0;

   while (at < text.size())
   {
      size_t start = at;
      char next = text[at];
      std::string_view pair = text.substr(at, kOperatorLength);
      ends_with_word = false;
      is_in_comment = false;

      if (pair == kLineComment || pair == kBlockComment)
      {
         bool is_line = pair == kLineComment;
         size_t end = text.find(is_line ? "\n" : kCommentEnd, at + kOperatorLength);
         is_in_comment = end == std::string_view::npos;
         at = is_in_comment ? text.size() : end + (is_line ? 0 : kCommentEnd.size());
      }
      else if (next == '"')
      {
         at = end_of_text(text, at);
         words.emplace_back("\"\"");
      }
      else if (is_word_part(next))
      {
         while (at < text.size() && is_word_part(text[at]))
         {
            at++;
         }

         words.emplace_back(text.substr(start, at - start));
         ends_with_word = at == text.size() && !is_digit(next);
      }
      else if (std::ranges::find(kOperators, pair) != kOperators.end())
      {
         words.emplace_back(pair);
         at += kOperatorLength;
      }
      else
      {
         at++;

         if (next == '{')
         {
            blocks.push_back(opened_by(words, blocks.empty() ? Block::Top : blocks.back()));
            words.clear();
         }
         else if (next == '}' || next == ';')
         {
            if (next == '}' && !blocks.empty())
            {
               blocks.pop_back();
            }

            words.clear();
         }
         else if (!is_space(next))
         {
            while (at < text.size() && is_continuation(text[at]))
            {
               at++;
            }

            words.emplace_back(text.substr(start, at - start));
         }
      }
   }

   if (ends_with_word)
   {
      partial = words.back();
      words.pop_back();
   }

   block = blocks.empty() ? Block::Top : blocks.back();
}

} // namespace jasper
