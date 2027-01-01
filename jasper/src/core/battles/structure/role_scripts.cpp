/// @file
/// See role_scripts.h.
#include "battles/structure/role_scripts.h"

#include <algorithm>

#include "battles/structure/record.h"
#include "compilers/battles/record_layout.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::role_scripts
{

namespace
{

constexpr const char* kRecord = "record";
constexpr const char* kGet = "role_get";
constexpr const char* kSet = "role_set";

/// A word or sign of a source.
struct Word
{
   std::string text;
   int line;
};

/// A statement with a role.
struct Use
{
   int line;
   std::string statement;
   std::string role;
};

bool is_word_part(char letter)
{
   return (letter >= 'a' && letter <= 'z') || (letter >= 'A' && letter <= 'Z') || (letter >= '0' && letter <= '9') ||
          letter == '_';
}

bool is_space(char letter)
{
   return letter == ' ' || (letter >= '\t' && letter <= '\r');
}

/// The place behind a quoted text, or behind its first quote when it has no end on its line.
size_t end_of_text(const std::string& text, size_t start)
{
   constexpr size_t kEscape = 2;

   for (size_t at = start + 1; at < text.size() && text[at] != '\n';)
   {
      if (text[at] == '"')
      {
         return at + 1;
      }

      at += text[at] == '\\' ? kEscape : 1;
   }

   return start + 1;
}

/// The place behind a comment that starts here, or the same place.
size_t end_of_comment(const std::string& text, size_t start)
{
   constexpr std::string_view kEnd = "*/";

   if (text.compare(start, kEnd.size(), "//") == 0)
   {
      return std::min(text.find('\n', start), text.size());
   }

   if (text.compare(start, kEnd.size(), "/*") == 0)
   {
      size_t end = text.find(kEnd, start + kEnd.size());
      return end == std::string::npos ? start : end + kEnd.size();
   }

   return start;
}

std::vector<Word> words_in(const std::string& text)
{
   std::vector<Word> words;
   int line = 1;
   size_t at = 0;

   while (at < text.size())
   {
      size_t end = end_of_comment(text, at);
      bool is_skipped = end != at || is_space(text[at]);

      if (end == at)
      {
         end = text[at] == '"' ? end_of_text(text, at) : at + 1;

         while (is_word_part(text[at]) && end < text.size() && is_word_part(text[end]))
         {
            end++;
         }
      }

      if (!is_skipped)
      {
         words.push_back({text.substr(at, end - at), line});
      }

      line += static_cast<int>(std::count(text.begin() + static_cast<std::ptrdiff_t>(at),
                                          text.begin() + static_cast<std::ptrdiff_t>(end), '\n'));
      at = end;
   }

   return words;
}

/// The second argument of the call that starts at a place, or nothing.
std::optional<std::string> second_argument(const std::vector<Word>& words, size_t start)
{
   int depth = 0;

   for (size_t at = start; at + 1 < words.size() && depth >= 0; at++)
   {
      depth += words[at].text == "(" ? 1 : words[at].text == ")" ? -1 : 0;

      if (words[at].text == "," && depth == 0)
      {
         return words[at + 1].text;
      }
   }

   return std::nullopt;
}

std::vector<Use> uses_in(const std::string& text)
{
   constexpr size_t kHead = 2;   // The statement's word and its parenthesis.
   std::vector<Word> words = words_in(text);
   std::vector<Use> found;

   for (size_t i = 0; i + 1 < words.size(); i++)
   {
      if ((words[i].text == kGet || words[i].text == kSet) && words[i + 1].text == "(")
      {
         if (std::optional<std::string> role = second_argument(words, i + kHead))
         {
            found.push_back({words[i].line, words[i].text, *role});
         }
      }
   }

   return found;
}

std::optional<int64_t> number_of(const std::string& text)
{
   constexpr int kDecimal = 10;
   constexpr int kHexadecimal = 16;
   constexpr size_t kPrefix = 2;

   if (text[0] < '0' || text[0] > '9')
   {
      return std::nullopt;
   }

   return text.starts_with("0x") || text.starts_with("0X") ? whole_number(text.substr(kPrefix), kHexadecimal)
                                                            : whole_number(text, kDecimal);
}

/// The game's scripts manifest when it is this battle's, or nothing.
std::optional<json::Object> manifest_of(const BattleProject& project, const std::filesystem::path& path)
{
   try
   {
      json::Object manifest = json::load(path);
      const std::string* named = manifest.text("battle");
      bool is_ours = named == nullptr ||
                     real_path(path.parent_path() / *named) == real_path(project.battle().path());
      return is_ours ? std::optional(std::move(manifest)) : std::nullopt;
   }
   catch (const StudioError&)
   {
      return std::nullopt;   // The Scripts page reports it.
   }
}

} // namespace

std::vector<std::string> users(const BattleProject& project, const std::string& name, std::optional<int> first_moved)
{
   std::optional<std::filesystem::path> path = project.scripts_file();
   std::optional<json::Object> manifest = path ? manifest_of(project, *path) : std::nullopt;

   if (!manifest)
   {
      return {};
   }

   std::vector<RoleRow> rows = record::rows(project);
   int64_t end = battles::RecordLayout::kFirstCustom + std::ranges::count_if(rows, &RoleRow::is_custom);
   std::vector<std::string> found;

   for (const std::string& source : manifest->texts("sources"))
   {
      try
      {
         for (const Use& use : uses_in(read_text_file(path->parent_path() / source)))
         {
            std::string place = message("scripts: ", source, " line ", use.line, " (", use.statement);
            std::optional<int64_t> number = number_of(use.role);

            if (use.role == name)
            {
               found.push_back(message(place, " ", name, ")"));
            }
            else if (number && first_moved && *number >= *first_moved && *number < end)
            {
               found.push_back(message(place, " role ID ", use.role, ": a custom role's ID moves)"));
            }
         }
      }
      catch (const StudioError&)
      {
         // The Scripts page reports a source that can't be read.
      }
   }

   if (const json::Object* placeholders = manifest->child("placeholders"))
   {
      for (const auto& [key, value] : *placeholders)
      {
         if (value.object() != nullptr && value.object()->get(kRecord).is(name))
         {
            found.push_back(message("scripts: placeholder {", key, "} (", kRecord, " ", name, ")"));
         }
      }
   }

   return found;
}

} // namespace jasper::battle_edits::role_scripts
