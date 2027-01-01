/// @file
/// See game_upgrade.h.
#include "games/game_upgrade.h"

#include <algorithm>
#include <array>
#include <ctime>
#include <regex>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"

namespace jasper::game_upgrade
{

namespace
{

constexpr const char* kSchema = "schema";
constexpr const char* kJson = ".json";

/// Folders without data files of the game; hidden ones are left out too.
constexpr std::array<const char*, 5> kSkipped = {kBackups, "build", ".venv", "node_modules", "__pycache__"};

/// Lines of the upgrade a dialog lists.
constexpr size_t kShownLines = 12;

/// What a schema names, or nothing for one of another kind.
std::optional<std::pair<std::string, int64_t>> schema_of(const json::Object& data)
{
   static const std::regex kPattern("(capsule\\.[a-z_-]+)/([0-9]+)");
   std::smatch found;
   std::string schema = data.text_or(kSchema, "");

   if (!std::regex_match(schema, found, kPattern))
   {
      return std::nullopt;
   }

   constexpr int kDecimal = 10;
   constexpr size_t kVersionGroup = 2;
   return std::pair(found.str(1), whole_number(found.str(kVersionGroup), kDecimal).value_or(0));
}

/// The data files of a game, from its folder, in order.
std::vector<std::filesystem::path> data_files(const std::filesystem::path& game)
{
   std::vector<std::filesystem::path> files;
   std::filesystem::recursive_directory_iterator entry(game);

   for (; entry != std::filesystem::recursive_directory_iterator(); ++entry)
   {
      std::string name = entry->path().filename().string();

      if (entry->is_directory())
      {
         if (name.starts_with('.') || std::ranges::find(kSkipped, name) != kSkipped.end())
         {
            entry.disable_recursion_pending();
         }
      }
      else if (entry->path().extension() == kJson)
      {
         files.push_back(entry->path().lexically_relative(game));
      }
   }

   std::ranges::sort(files);
   return files;
}

/// Takes a document through the steps from its version on.
FilePlan upgraded(const std::filesystem::path& path, json::Object data, const std::vector<Step>& known)
{
   FilePlan file = {path, std::move(data), {}, {path}};

   while (auto schema = schema_of(file.upgraded))
   {
      auto step = std::ranges::find_if(known, [&](const Step& one)
      {
         return one.kind == schema->first && one.from == schema->second;
      });

      if (step == known.end())
      {
         break;
      }

      step->upgrade(file.upgraded, file.context);
      file.steps.push_back(&*step);

      // A step that forgot to raise the version is a mistake in the step.
      if (schema_of(file.upgraded) != std::pair(step->kind, step->from + 1))
      {
         throw DocumentError(message(path.generic_string(), ": the step from ", step->kind, "/", step->from,
                                     " did not produce ", step->kind, "/", step->from + 1));
      }
   }

   return file;
}

std::vector<std::string> lines_of_plan(const Plan& plan)
{
   std::vector<std::string> lines;

   for (const FilePlan& file : plan.files)
   {
      for (const Step* step : file.steps)
      {
         lines.push_back(message(file.path.generic_string(), ": ", step->kind, "/", step->from, " -> ", step->from + 1,
                                 " (", step->release, "): ", step->summary));
      }

      for (const auto& [path, data] : file.context.new_files)
      {
         lines.push_back(path.generic_string() + ": new file");
      }
   }

   for (const FilePlan& file : plan.files)
   {
      for (const std::string& note : file.context.notes)
      {
         lines.push_back("note: " + note);
      }
   }

   return lines;
}

/// The time now, for a folder's name.
std::string time_stamp()
{
   constexpr size_t kRoom = 32;
   std::array<char, kRoom> room{};
   std::time_t now = std::time(nullptr);
   std::tm parts{};
   gmtime_r(&now, &parts);
   return {room.data(), std::strftime(room.data(), room.size(), "%Y%m%dT%H%M%SZ", &parts)};
}

/// A file as it will be, first written beside its place.
struct Written
{
   std::filesystem::path temporary;
   std::filesystem::path path;
};

/// Writes several files: when one can't be written, none is replaced.
void write_all(const std::vector<std::pair<std::filesystem::path, std::string>>& files)
{
   std::vector<Written> written;
   std::error_code none;

   try
   {
      for (const auto& [path, text] : files)
      {
         written.push_back({path.parent_path() / message(".", path.filename().string(), ".upgraded"), path});
         write_text_file(written.back().temporary, text);
      }
   }
   catch (const StudioError&)
   {
      for (const Written& one : written)
      {
         std::filesystem::remove(one.temporary, none);
      }

      throw;
   }

   for (const Written& one : written)
   {
      std::error_code problem;
      std::filesystem::rename(one.temporary, one.path, problem);

      if (problem)
      {
         throw FileError(message(one.path.string(), ": ", problem.message()));
      }
   }
}

} // namespace

const std::vector<Step>& steps()
{
   static const std::vector<Step> kSteps;
   return kSteps;
}

Plan plan(const std::filesystem::path& project, const std::vector<Step>& known)
{
   Plan plan = {project_manifest::game_folder(full_path(project)), {}, {}};

   // Without steps nothing can change, and a large game has thousands of files.
   if (known.empty())
   {
      return plan;
   }

   for (const std::filesystem::path& path : data_files(plan.game))
   {
      try
      {
         json::Value data = json::parse(read_text_file(plan.game / path));

         if (data.object() == nullptr)
         {
            continue;
         }

         FilePlan file = upgraded(path, *data.object(), known);

         if (!file.steps.empty())
         {
            plan.files.push_back(std::move(file));
         }
      }
      catch (const JsonError&)
      {
         // Another program's file with this ending.
      }
      catch (const StudioError& e)
      {
         plan.refused.push_back(message(path.generic_string(), ": ", e.what()));
      }
   }

   return plan;
}

std::string shown(const std::vector<std::string>& lines)
{
   std::vector<std::string> first(lines.begin(), lines.begin() + static_cast<std::ptrdiff_t>(
                                                                    std::min(lines.size(), kShownLines)));

   if (lines.size() > kShownLines)
   {
      first.push_back(message("... and ", lines.size() - kShownLines, " more"));
   }

   return join(first, "\n");
}

std::string describe(const Plan& plan)
{
   bool is_one = plan.files.size() == 1;
   return message("This game was made with an older release: ", plan.files.size(), " of its files ",
                  is_one ? "is" : "are", " in an older format.\n\nUpgrade ", is_one ? "it" : "them",
                  " now? The originals are copied to ", kBackups, "/ in the game folder first.\n\n",
                  shown(lines_of_plan(plan)));
}

std::optional<std::filesystem::path> apply(const Plan& plan)
{
   if (!plan.refused.empty())
   {
      throw DocumentError("refused files: " + join(plan.refused, "; "));
   }

   if (plan.files.empty())
   {
      return std::nullopt;
   }

   std::vector<std::pair<std::filesystem::path, std::string>> files;

   for (const FilePlan& file : plan.files)
   {
      for (const auto& [path, data] : file.context.new_files)
      {
         if (is_there(plan.game / path))
         {
            throw DocumentError(message(file.path.generic_string(), ": the upgrade adds ", path.generic_string(),
                                        ", which exists already; nothing written"));
         }

         files.emplace_back(plan.game / path, json::format_as_tools(data) + "\n");
      }
   }

   // The changed files come after the new ones: when a write fails in between, the old documents still upgrade.
   for (const FilePlan& file : plan.files)
   {
      files.emplace_back(plan.game / file.path, json::format_as_tools(file.upgraded) + "\n");
   }

   std::filesystem::path backup = plan.game / kBackups / time_stamp();

   for (const FilePlan& file : plan.files)
   {
      copy_whole_file(plan.game / file.path, backup / file.path);
   }

   write_all(files);
   return backup;
}

} // namespace jasper::game_upgrade
