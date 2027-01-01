/// @file
/// See door_sounds.h.
#include "assets/doors/door_sounds.h"

#include <algorithm>
#include <map>
#include <optional>
#include <regex>

#include "assets/asset_list.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/nearby_files.h"
#include "pages/project_manifest.h"
#include "text.h"

namespace jasper
{

namespace
{

namespace fs = std::filesystem;

constexpr std::string_view kPrefix = "sound:";

std::optional<json::Object> read(const fs::path& path)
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

/// The game's scripts manifest: the one its project names, or else that of a world near.
std::optional<fs::path> scripts_near(const fs::path& manifest)
{
   if (std::optional<fs::path> named = project_manifest::file_of_game(manifest, "scripts"); named && is_there(*named))
   {
      return named;
   }

   for (const fs::path& world : DoorSounds::worlds_near(manifest))
   {
      std::optional<json::Object> data = read(world);
      const std::string* scripts = data ? data->text("scripts") : nullptr;

      if (scripts != nullptr && is_there(world.parent_path() / *scripts))
      {
         return real_path(world.parent_path() / *scripts);
      }
   }

   return std::nullopt;
}

/// The names of the constants a script source declares.
std::vector<std::string> constants(const fs::path& path)
{
   static const std::regex kDeclaration(R"(^[ \t]*const[ \t]+([A-Za-z_]\w*)[ \t]*=.*)");
   std::vector<std::string> names;

   try
   {
      for (const std::string& line : lines_of(read_text_file(path)))
      {
         if (std::smatch parts; std::regex_match(line, parts, kDeclaration))
         {
            names.push_back(parts[1]);
         }
      }
   }
   catch (const StudioError&)
   {
      // The Scripts page tells what is wrong with it.
   }

   return names;
}

} // namespace

std::vector<fs::path> DoorSounds::worlds_near(const fs::path& manifest)
{
   return nearby_files::find(manifest, "maps", "world.json");
}

DoorSounds DoorSounds::of(const Document& manifest)
{
   std::optional<fs::path> scripts = scripts_near(manifest.path());
   DoorSounds sounds = {{}, scripts.has_value()};
   std::ranges::copy_if(asset_list::keys(manifest.data()), std::inserter(sounds.keys, sounds.keys.end()),
                        [](const std::string& key) { return key.starts_with(kPrefix); });
   std::optional<json::Object> data = scripts ? read(*scripts) : std::nullopt;

   for (const std::string& source : data ? data->texts("sources") : std::vector<std::string>())
   {
      for (const std::string& name : constants(scripts->parent_path() / source))
      {
         sounds.keys.insert(message(kPrefix, name));
      }
   }

   return sounds;
}

std::vector<std::string> DoorSounds::problems(const json::Object& door) const
{
   std::string looked = has_scripts ? "a sound asset or a scripts constant"
                                    : "a sound asset (no scripts manifest found near the manifest)";
   const json::Object* given = door.child("sounds");
   std::vector<std::string> found;

   for (const auto& [which, sound] : given != nullptr ? std::map(given->begin(), given->end())
                                                      : std::map<std::string, json::Value>())
   {
      std::string where = message("warning: ", json::words(door.get("key")), " ", which, " sound");
      const std::string* name = sound.text();

      if (name == nullptr || !name->starts_with(kPrefix))
      {
         found.push_back(message(where, " ", json::repr(sound), " is no sound key (", kPrefix, "NAME)"));
      }
      else if (!keys.contains(*name))
      {
         found.push_back(message(where, " ", *name, ": the game has no such sound (", looked, ")"));
      }
   }

   return found;
}

} // namespace jasper
