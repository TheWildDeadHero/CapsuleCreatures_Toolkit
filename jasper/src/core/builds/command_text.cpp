/// @file
/// See command_text.h.
#include "builds/command_text.h"

#include <algorithm>

#include "collections.h"
#include "text.h"

namespace jasper::command_text
{

namespace
{

constexpr std::string_view kBlanks = " \t\r\n";
constexpr std::string_view kSafeSigns = "_@%+=:,./-";

bool is_safe(char c)
{
   return (c >= '0' && c <= '9') || (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') ||
          kSafeSigns.find(c) != std::string_view::npos;
}

std::string quoted(const std::string& word)
{
   return !word.empty() && std::ranges::all_of(word, is_safe) ? word
                                                              : "'" + replaced(word, "'", R"('"'"')") + "'";
}

} // namespace

std::string join(const std::vector<std::string>& words)
{
   return jasper::join(mapped(words, quoted), " ");
}

std::vector<std::string> split(std::string_view line)
{
   std::vector<std::string> words;
   bool is_in_word = false;
   char quote = 0;   // The one that is open, or 0.

   for (size_t i = 0; i < line.size(); i++)
   {
      char c = line[i];
      char next = i + 1 < line.size() ? line[i + 1] : '\0';

      if (quote == 0 && kBlanks.find(c) != std::string_view::npos)
      {
         is_in_word = false;
         continue;
      }

      if (!is_in_word)
      {
         words.emplace_back();
         is_in_word = true;
      }

      if (quote != 0 && c == quote)
      {
         quote = 0;
      }
      else if (quote == 0 && (c == '"' || c == '\''))
      {
         quote = c;
      }
      else if (c == '\\' && next != 0 && (quote == 0 || (quote == '"' && (next == '"' || next == '\\'))))
      {
         words.back() += next;
         i++;
      }
      else
      {
         words.back() += c;
      }
   }

   return words;
}

} // namespace jasper::command_text
