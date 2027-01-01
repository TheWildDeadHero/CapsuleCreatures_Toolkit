/// @file
/// See targets.h.
#include "battles/targets.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "collections.h"
#include "pages/project_manifest.h"

namespace jasper::battle_edits::targets
{

namespace
{

constexpr const char* kKey = "targets";

} // namespace

const std::vector<std::string>& usual()
{
   static const std::vector<std::string> kUsual = {"gba"};
   return kUsual;
}

std::vector<std::string> of(const std::filesystem::path& file)
{
   std::optional<std::filesystem::path> project = project_manifest::find(file);

   if (!project)
   {
      return usual();
   }

   json::Value given;

   try
   {
      given = json::load(*project).get(kKey);
   }
   catch (const StudioError& error)
   {
      deny("cannot read ", project->string(), ": ", error.what());
   }

   if (given.is_null())
   {
      return usual();
   }

   const std::vector<std::string>& known = battles::PlatformLimits::platforms();
   const json::Array* list = given.array();
   bool is_right = list != nullptr && !list->empty() && std::ranges::all_of(*list, [&](const json::Value& one)
   {
      return one.text() != nullptr && contains(known, *one.text());
   });

   if (!is_right)
   {
      deny(project->string(), ": ", kKey, " lists platforms (", join(known, ", "), "), got ", json::repr(given));
   }

   return distinct(list->texts());
}

int least(const std::vector<std::string>& platforms, int battles::PlatformLimits::* limit)
{
   return std::ranges::min(mapped(platforms, [limit](const std::string& one)
   {
      return battles::PlatformLimits::of(one).*limit;
   }));
}

const std::vector<std::string>& or_usual(const std::vector<std::string>& platforms)
{
   return platforms.empty() ? usual() : platforms;
}

} // namespace jasper::battle_edits::targets
