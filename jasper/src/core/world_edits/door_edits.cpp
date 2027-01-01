/// @file
/// See door_edits.h.
#include "world_edits/door_edits.h"

#include <algorithm>
#include <map>
#include <memory>
#include <set>

#include "compilers/compiled_map.h"
#include "compilers/world_bindings.h"
#include "errors.h"
#include "json/json_text.h"
#include "pages/nearby_files.h"
#include "text.h"
#include "world_edits/event_edits.h"
#include "worlds/world.h"

namespace jasper::door_edits
{

namespace
{

constexpr const char* kAssetsFile = "assets.json";

/// Keeps bindings the engine takes.
void store(json::Object& world, json::Array bindings)
{
   DoorRule::read(json::Object{{kKey, bindings}});
   world.set(kKey, std::move(bindings));
}

void fill(json::Object& binding, const std::vector<std::string>& values)
{
   for (size_t i = 0; i < kFields.size() && i < values.size(); i++)
   {
      binding.set(kFields[i], values[i]);
   }
}

size_t known(const json::Array& bindings, int index)
{
   if (index < 0 || index >= static_cast<int>(bindings.size()))
   {
      throw DocumentError(message("no door binding ", index));
   }

   return static_cast<size_t>(index);
}

/// Which door a metatile of a map shows, by its place in the map's dictionary.
std::map<size_t, DoorCell> bound_metatiles(const std::vector<const json::Object*>& rules, const CompiledMap& map)
{
   std::map<size_t, DoorCell> bound;

   for (size_t id = 0; id < map.dictionary.size(); id++)
   {
      auto [tileset, metatile] = split_once(map.dictionary[id], '/');

      for (const json::Object* rule : rules)
      {
         const json::Value& wanted = rule->get("tileset");

         if (rule->get("metatile").is(metatile) && (wanted.is(DoorRule::kAnyTileset) || wanted.is(tileset)))
         {
            bound[id] = {{}, rule->text_or("door", ""), "metatile " + map.dictionary[id]};
            break;
         }
      }
   }

   return bound;
}

/// The painted cells of a map, rows first.
std::vector<Cell> painted_cells(const CompiledMap& map)
{
   CellArea area = {map.grid.x * kChunk, map.grid.y * kChunk, map.grid.w * kChunk, map.grid.h * kChunk};
   std::vector<Cell> cells = area.cells();
   std::erase_if(cells, [&](Cell cell)
   {
      auto chunk = map.chunk_index.find(chunk_of(cell));
      return chunk == map.chunk_index.end() || map.chunks[chunk->second].cells[index_in_chunk(cell)] == kUnpainted;
   });
   return cells;
}

} // namespace

json::Array bindings(const json::Object& world)
{
   return world.array(kKey) != nullptr ? *world.array(kKey) : json::Array();
}

void add(json::Object& world, const std::vector<std::string>& values)
{
   json::Array all = bindings(world);
   json::Object binding;
   fill(binding, values);
   all.add(std::move(binding));
   store(world, std::move(all));
}

void set(json::Object& world, int index, const std::vector<std::string>& values)
{
   json::Array all = bindings(world);
   json::Object* binding = all.edit(known(all, index)).edit_object();

   if (binding == nullptr)
   {
      throw DocumentError(message("no door binding ", index));
   }

   fill(*binding, values);
   store(world, std::move(all));
}

void remove(json::Object& world, int index)
{
   json::Array all = bindings(world);
   all.remove_at(known(all, index));

   if (all.empty())
   {
      world.remove(kKey);
   }
   else
   {
      world.set(kKey, std::move(all));
   }
}

std::vector<std::string> door_keys(const World& world)
{
   std::set<std::string> keys;

   for (const json::Object* binding : world.file().data().objects(kKey))
   {
      if (const std::string* door = binding->text("door"))
      {
         keys.insert(*door);
      }
   }

   for (const std::filesystem::path& file : nearby_files::find(world.file().path(), "assets", kAssetsFile))
   {
      try
      {
         json::Object assets = json::load(file);

         for (const json::Object* asset : assets.objects("assets"))
         {
            const std::string* key = asset->text("key");

            if (key != nullptr && asset->get("kind").is(DoorRule::kNameSpace))
            {
               keys.insert(*key);
            }
         }
      }
      catch (const StudioError&)
      {
         // Its doors are missing from the list; the world can still name them.
      }
   }

   return {keys.begin(), keys.end()};
}

std::vector<DoorCell> cells(World& world, const std::string& map_name, const std::string& door)
{
   std::vector<DoorCell> found;
   std::set<std::pair<int, int>> seen;

   if (const json::Object* events = world.map(map_name).data().child("events"))
   {
      size_t number = 0;

      for (const json::Object* warp : events->objects("warps"))
      {
         const std::string* own = warp->text("door");
         std::optional<Cell> cell = event_edits::cell_of(*warp);

         if (own != nullptr && *own == door && cell)
         {
            found.push_back({*cell, *own, message("warp ", number)});
            seen.emplace(cell->x, cell->y);
         }

         number++;
      }
   }

   std::vector<const json::Object*> rules = world.file().data().objects(kKey);
   std::erase_if(rules, [&](const json::Object* rule) { return !rule->get("door").is(door); });
   std::shared_ptr<const CompiledMap> map = rules.empty() ? nullptr : world.compiled_map(map_name).value;

   if (map == nullptr)
   {
      return found;
   }

   std::map<size_t, DoorCell> bound = bound_metatiles(rules, *map);

   for (Cell cell : bound.empty() ? std::vector<Cell>() : painted_cells(*map))
   {
      for (size_t layer = 0; layer < map->layers.size() && !seen.contains({cell.x, cell.y}); layer++)
      {
         if (auto hit = bound.find(map->metatile_at(layer, cell)); hit != bound.end())
         {
            found.push_back({cell, hit->second.door, hit->second.source});
            break;
         }
      }
   }

   return found;
}

std::optional<std::pair<std::string, DoorCell>> find(World& world, const std::string& door, const std::string& first)
{
   std::set<std::string> tilesets;

   for (const json::Object* rule : world.file().data().objects(kKey))
   {
      if (rule->get("door").is(door))
      {
         tilesets.insert(rule->text_or("tileset", ""));
      }
   }

   std::vector<std::string> maps = world.map_names();
   std::ranges::stable_partition(maps, [&](const std::string& map) { return map == first; });

   for (const std::string& map : maps)
   {
      std::vector<std::string> used = world.tilesets_of(world.map(map).data());
      bool has_rule = tilesets.contains(DoorRule::kAnyTileset) ||
                      std::ranges::any_of(used, [&](const std::string& name) { return tilesets.contains(name); });
      std::vector<DoorCell> places = map == first || has_rule ? cells(world, map, door) : std::vector<DoorCell>();

      if (!places.empty())
      {
         return std::pair(map, places.front());
      }
   }

   return std::nullopt;
}

} // namespace jasper::door_edits
