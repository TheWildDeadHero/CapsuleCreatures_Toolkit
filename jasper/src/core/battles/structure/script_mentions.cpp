/// @file
/// See script_mentions.h.
#include "battles/structure/script_mentions.h"

#include <algorithm>
#include <filesystem>

#include "collections.h"
#include "files.h"
#include "scripts/script_language.h"
#include "text.h"

namespace jasper::battle_edits::script_mentions
{

namespace
{

constexpr const char* kEnding = ".cscript";
constexpr const char* kText = "text";

std::vector<std::filesystem::path> files_in(const std::filesystem::path& folder)
{
   std::vector<std::filesystem::path> found;
   std::error_code ignored;
   auto options = std::filesystem::directory_options::skip_permission_denied;

   for (const auto& entry : std::filesystem::recursive_directory_iterator(folder, options, ignored))
   {
      if (entry.path().extension() == kEnding && entry.is_regular_file(ignored))
      {
         found.push_back(entry.path());
      }
   }

   std::ranges::sort(found, std::less(), [](const std::filesystem::path& path) { return path.string(); });
   return found;
}

std::vector<std::string> lines_of_file(const BattleProject& project, const std::filesystem::path& file)
{
   std::shared_ptr<Document> open = project.workspace().find(real_path(file));
   return split(open && open->is_text() ? open->data().text_or(kText, "") : read_text_file(file), '\n');
}

} // namespace

std::string pattern_of(const std::string& text)
{
   static const std::string kSpecial = R"(\^$.|?*+()[]{}/)";
   std::string made;

   for (char letter : text)
   {
      if (kSpecial.find(letter) != std::string::npos)
      {
         made += '\\';
      }

      made += letter;
   }

   return made;
}

std::vector<std::string> find(const BattleProject& project, const std::regex& pattern, bool skips_comments)
{
   std::vector<std::string> found;
   std::optional<std::filesystem::path> manifest = project.scripts_file();

   if (!manifest)
   {
      return found;
   }

   for (const std::filesystem::path& file : files_in(manifest->parent_path()))
   {
      try
      {
         std::string name = relative_path(file, manifest->parent_path());
         int number = 0;

         for (const std::string& line : lines_of_file(project, file))
         {
            number++;

            if (std::regex_search(skips_comments ? line.substr(0, line.find("//")) : line, pattern))
            {
               found.push_back(message(name, ": line ", number));
            }
         }
      }
      catch (const StudioError&)
      {
         // A file that can't be read is the Scripts page's to report.
      }
   }

   return found;
}

std::vector<std::string> follow(BattleProject& project, const StatementName& where, const std::string& old,
                                const std::string& name, const std::vector<Renamed>& identifiers)
{
   std::optional<std::filesystem::path> manifest = project.scripts_file();

   if (old == name || !manifest)
   {
      return {};
   }

   ScriptLanguage language(ScriptMachine::of_engine(project.engine()()));
   ScriptFollowing done = script_following::follow(*manifest, project.workspace(), language.keywords, where,
                                                   {old, name}, identifiers);
   std::ranges::for_each(done.documents, [&](const std::shared_ptr<Document>& one) { project.follow(one); });
   return mapped(done.places, [](const std::string& place) { return "scripts: " + place; });
}

} // namespace jasper::battle_edits::script_mentions
