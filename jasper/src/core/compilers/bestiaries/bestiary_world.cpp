/// @file
/// See bestiary_world.h.
#include "compilers/bestiaries/bestiary_world.h"

#include <algorithm>

#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/manifests.h"
#include "compilers/movement_rules.h"
#include "files.h"
#include "json/json_text.h"

namespace jasper::bestiaries
{

namespace
{

/// The keys a world manifest may have.
const manifests::Keys kWorldKeys = {
   "schema", "id", "vehicle_classes", "behaviors", "elevations", "elevation_priority", "tilesets", "maps", "start",
   "map_groups", "battle", "encounter_methods", "encounter_conditions", "encounter_tables", "scripts", "step_hooks",
   "transition", "banner_styles", "locations", "object_kinds", "map_tags", "flight_points", "darkness_levels",
   "draw_order", "doors", "interactions", "spotters", "clock", "plots", "map_kinds", "fade_rules", "worlds",
   "advanced",
};

/// The entries that live somewhere in a level, from 1.
std::vector<int> living_in(const WorldTree::Place& level,
                           const std::vector<std::optional<WorldTree::Place>>& areas, const Habitat* habitat,
                           const std::string& where)
{
   if (habitat == nullptr)
   {
      refuse(where, ": entries \"", kHabitat, "\" needs the habitat function");
   }

   std::vector<int> found;
   int number = 0;

   for (const EntryHabitat& entry : habitat->entries)
   {
      number++;
      bool is_there = std::ranges::any_of(entry.places, [&](const HabitatPlace& place)
      {
         const std::optional<WorldTree::Place>& area = areas[static_cast<size_t>(place.area)];
         return area && area->is_in(level);
      });

      if (is_there)
      {
         found.push_back(number);
      }
   }

   if (found.empty())
   {
      refuse(where, ": no entry's habitat lists an area under ", level.label());
   }

   return found;
}

} // namespace

WorldReader::WorldReader(const std::filesystem::path& path, const ManifestSources& sources)
   : path_(path), sources_(sources), told_(message("world ", path.filename().string(), ": "))
{
   world_ = told_as(told_, [&]
   {
      json::Value read = sources.load(path, "world");

      if (json::Object* found = read.edit_object())
      {
         found->remove("ext");
      }

      return manifests::check_keys(read, kWorldKeys, "world");
   });

   const json::Object* maps = world_.child(kMaps);
   names_ = maps != nullptr ? maps->keys() : std::vector<std::string>();

   for (const std::string& name : names_)
   {
      maps_.emplace_back(name, real_path(path.parent_path() / maps->text_or(name, "")));
   }
}

const std::vector<std::string>& WorldReader::map_names() const
{
   return names_;
}

std::optional<std::filesystem::path> WorldReader::battle() const
{
   const std::string* file = world_.text("battle");
   return file != nullptr ? std::optional(real_path(path_.parent_path() / *file)) : std::nullopt;
}

std::shared_ptr<const WorldTree> WorldReader::tree() const
{
   return told_as(told_, [&] { return WorldTree::read(world_, names_); });
}

encounter_compiler::Encounters WorldReader::encounters() const
{
   return told_as(told_, [&]
   {
      ManifestSources files = sources_;

      if (std::shared_ptr<const WorldTree> levels = WorldTree::read(world_, names_))
      {
         for (const auto& [name, file] : maps_)
         {
            json::Value read = sources_.load(file, message("map ", json::repr(name)));

            if (const json::Object* map = read.object())
            {
               files.documents[file] = levels->resolved_map(name, *map, file, path_);
            }
         }
      }

      return encounter_compiler::compile(world_, path_, VehicleClass::names(world_), maps_, files);
   });
}

std::optional<Places> WorldReader::places(const std::vector<Area>& areas, std::vector<Dex>& dexes,
                                          const Habitat* habitat, const std::string& where) const
{
   std::shared_ptr<const WorldTree> levels = tree();

   if (!levels)
   {
      auto scoped = std::ranges::find_if(dexes, [](const Dex& dex) { return dex.scope.has_value(); });

      if (scoped != dexes.end())
      {
         refuse(where, ": dex ", json::repr(scoped->name), " has a scope, but the world has no worlds tree");
      }

      return std::nullopt;
   }

   Places made = {.areas = {}, .dexes = {}, .levels = levels->places()};

   for (const Area& area : areas)
   {
      made.areas.push_back(levels->place_of(area.maps, message(where, ": area ", json::repr(area.name))));
   }

   for (Dex& dex : dexes)
   {
      if (!dex.scope)
      {
         made.dexes.emplace_back();
         continue;
      }

      const auto& [kind, name] = *dex.scope;
      std::string here = message(where, ": dex ", json::repr(dex.name));
      std::optional<WorldTree::Place> level = levels->find(kind, name);

      if (!level)
      {
         refuse(here, " scope: no ", kind, " ", json::repr(name), " in the world's worlds tree");
      }

      made.dexes.push_back(level);

      if (dex.is_from_habitat)
      {
         dex.entries = living_in(*level, made.areas, habitat, here);
      }
   }

   return made;
}

} // namespace jasper::bestiaries
