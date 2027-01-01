/// @file
/// See game_file.h.
#include "worlds/game_file.h"

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper::game_file
{

namespace
{

/// Key of the project manifest that names the world, relative to the game folder.
constexpr std::string_view kWorldKey = "maps";

} // namespace

std::filesystem::path world_path(const std::filesystem::path& path)
{
   std::filesystem::path full = full_path(path);
   json::Object data = json::load(full);

   if (data.get("schema").is(kWorldSchema))
   {
      return full;
   }

   if (!data.get("schema").is(kProjectSchema))
   {
      throw DocumentError(message(full.filename().string(),
                                  " is neither a game (project.json) nor a world (world.json)"));
   }

   const std::string* relative = data.text(kWorldKey);

   if (relative == nullptr || relative->empty())
   {
      throw DocumentError("this game has no world yet");
   }

   // Paths in the manifest count from the game folder, the one reference/ is in.
   return full_path(full.parent_path().parent_path() / *relative);
}

} // namespace jasper::game_file
