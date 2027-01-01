/// @file
/// See plan_files.h.
#include "assets/screens/plans/plan_files.h"

#include <algorithm>
#include <optional>

#include "assets/screens/plans/plan_edits.h"
#include "assets/screens/plans/plan_fields.h"
#include "assets/screens/plans/screen_plan.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::plan_files
{

namespace
{

constexpr const char* kFolder = "screens";
constexpr const char* kAssets = "assets";

std::optional<json::Object> read(const std::filesystem::path& path)
{
   try
   {
      return json::load(path);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

/// The files of a folder that end like a plan's, in order.
std::vector<std::filesystem::path> plans_in(const std::filesystem::path& folder)
{
   std::vector<std::filesystem::path> found;
   std::error_code problem;

   for (const auto& entry : std::filesystem::directory_iterator(folder, problem))
   {
      if (entry.path().filename().string().ends_with(kEnding) && entry.is_regular_file(problem))
      {
         found.push_back(entry.path());
      }
   }

   std::ranges::sort(found);
   return found;
}

} // namespace

std::vector<std::filesystem::path> of(const std::filesystem::path& manifest)
{
   std::vector<std::filesystem::path> found;
   std::filesystem::path folder = manifest.parent_path();
   std::filesystem::path wanted = real_path(manifest);

   for (const std::filesystem::path& place : {folder, folder / kFolder})
   {
      for (const std::filesystem::path& path : plans_in(place))
      {
         std::optional<json::Object> data = read(path);

         if (data && data->get("schema").is(ScreenPlan::kSchema) &&
             real_path(path.parent_path() / data->text_or(kAssets, "")) == wanted)
         {
            found.push_back(real_path(path));
         }
      }
   }

   return found;
}

std::vector<std::string> names(const std::filesystem::path& manifest)
{
   std::vector<std::string> found;

   for (const std::filesystem::path& path : of(manifest))
   {
      if (std::optional<json::Object> data = read(path); data && data->text("name") != nullptr)
      {
         found.push_back(*data->text("name"));
      }
   }

   return found;
}

std::filesystem::path create(const std::filesystem::path& manifest, const PlanWords& words, const std::string& name)
{
   plan_edits::check_name(name);
   std::filesystem::path path = manifest.parent_path() / kFolder / (name + kEnding);

   if (is_there(path))
   {
      throw DocumentError(message(path.filename().string(), " exists"));
   }

   json::save(path, empty(words, name, "../" + manifest.filename().string()));
   return path;
}

std::filesystem::path manifest_of(const Document& plan)
{
   return real_path(plan.path().parent_path() / plan.data().text_or(kAssets, kDefaultAssets));
}

json::Object empty(const PlanWords& words, const std::string& name, const std::string& assets)
{
   json::Object plan = {{"schema", ScreenPlan::kSchema}, {"name", name}, {kAssets, assets}, {"mode", 0}};

   for (const char* section : plan_fields::kSections)
   {
      plan.set(section, json::Array());
   }

   plan.set("steps", json::Array::of(words.default_steps));
   plan.set("transitions", plan_edits::default_transitions());
   return plan;
}

} // namespace jasper::plan_files
