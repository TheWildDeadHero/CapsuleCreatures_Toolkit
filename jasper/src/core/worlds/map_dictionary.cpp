/// @file
/// See map_dictionary.h.
#include "worlds/map_dictionary.h"

#include <algorithm>
#include <optional>
#include <set>
#include <unordered_map>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/map_cells.h"
#include "worlds/map_format.h"

namespace jasper::map_dictionary
{

namespace
{

/// Parts the tileset from the metatile in a name.
constexpr char kSeparator = '/';

std::vector<std::string> listed_names(const json::Object& map)
{
   const json::Array* listed = map.array("metatiles");
   return listed != nullptr ? listed->texts() : std::vector<std::string>();
}

std::vector<std::string> every_metatile(const std::vector<std::string>& tilesets, const MetatileNames& metatiles)
{
   std::vector<std::string> found;

   for (const std::string& tileset : tilesets)
   {
      for (const std::string& metatile : metatiles(tileset))
      {
         found.push_back(tileset + kSeparator + metatile);
      }
   }

   return found;
}

/// Visits every whole number in a list of rows.
template <typename Visit>
void each_number(const json::Array* rows, const Visit& visit)
{
   for (size_t y = 0; rows != nullptr && y < rows->size(); y++)
   {
      const json::Array* row = (*rows)[y].array();

      for (size_t x = 0; row != nullptr && x < row->size(); x++)
      {
         if (const int64_t* number = (*row)[x].integer())
         {
            visit(*number);
         }
      }
   }
}

/// Replaces every whole number in a list of rows. Rows that stay the same are left shared with their copies.
template <typename Change>
void replace_numbers(json::Array* rows, const Change& change)
{
   for (size_t y = 0; rows != nullptr && y < rows->size(); y++)
   {
      const json::Array* row = (*rows)[y].array();

      for (size_t x = 0; row != nullptr && x < row->size(); x++)
      {
         const int64_t* old = (*row)[x].integer();

         if (old == nullptr)
         {
            continue;
         }

         int64_t changed = change(*old);

         if (changed != *old)
         {
            json::Array* own = rows->edit(y).edit_array();
            own->edit(x) = changed;
            row = own;
         }
      }
   }
}

/// Visits every dictionary index a map holds: the border's patterns, then the chunks' grids.
template <typename Visit>
void each_entry(const json::Object& map, const Visit& visit)
{
   if (const json::Object* border = map.child("border"))
   {
      each_number(border->array("layers"), visit);
   }

   for (const json::Object* chunk : map_cells::chunks(map))
   {
      const json::Array* grids = chunk->array("layers");

      for (size_t i = 0; grids != nullptr && i < grids->size(); i++)
      {
         each_number((*grids)[i].array(), visit);
      }
   }
}

/// Runs a change on every chunk of a map.
template <typename Change>
void each_chunk(json::Object& map, const Change& change)
{
   json::Array* chunks = map.edit_array("chunks");

   for (size_t i = 0; chunks != nullptr && i < chunks->size(); i++)
   {
      if (json::Object* chunk = chunks->edit(i).edit_object())
      {
         change(*chunk);
      }
   }
}

/// Replaces every dictionary index a map holds.
template <typename Change>
void replace_entries(json::Object& map, const Change& change)
{
   if (json::Object* border = map.edit_child("border"))
   {
      replace_numbers(border->edit_array("layers"), change);
   }

   each_chunk(map, [&](json::Object& chunk)
   {
      json::Array* grids = chunk.edit_array("layers");

      for (size_t i = 0; grids != nullptr && i < grids->size(); i++)
      {
         replace_numbers(grids->edit(i).edit_array(), change);
      }
   });
}

/// Renumbers a map's cells from one dictionary to another, by name.
void renumber(json::Object& map, const std::vector<std::string>& old, const std::vector<std::string>& next)
{
   if (next.size() > kMaxMetatiles)
   {
      throw DocumentError(message("the map's tilesets offer ", next.size(), " metatiles; a dictionary holds ",
                                  kMaxMetatiles));
   }

   if (old == next)
   {
      return;
   }

   std::unordered_map<std::string, int64_t> position;

   for (size_t i = 0; i < next.size(); i++)
   {
      position[next[i]] = static_cast<int64_t>(i);
   }

   replace_entries(map, [&](int64_t entry)
   {
      bool is_known = entry >= 0 && static_cast<size_t>(entry) < old.size();
      std::string name = is_known ? old[static_cast<size_t>(entry)] : std::to_string(entry);
      auto found = is_known ? position.find(name) : position.end();

      if (found == position.end())
      {
         throw DocumentError(message("metatile ", name,
                                     " is painted on this map but leaves its dictionary; erase it first"));
      }

      return found->second;
   });
}

/// The entries of a list that are used, and where each one goes.
struct Compacted
{
   json::Array kept;
   std::vector<std::optional<int64_t>> new_index;
};

Compacted keep_used(const json::Array& listed, const std::set<int64_t>& used)
{
   Compacted result;

   for (size_t i = 0; i < listed.size(); i++)
   {
      bool is_used = used.contains(static_cast<int64_t>(i));
      result.new_index.push_back(is_used ? std::optional(static_cast<int64_t>(result.kept.size())) : std::nullopt);

      if (is_used)
      {
         result.kept.add(listed[i]);
      }
   }

   return result;
}

} // namespace

std::string tileset_of(const std::string& name)
{
   return split_once(name, kSeparator).first;
}

bool uses_all(const json::Object& map)
{
   return map.get("metatiles").is(kAllMetatiles);
}

std::vector<std::string> tilesets(const json::Object& map, const std::vector<std::string>& world_tilesets)
{
   if (const json::Array* listed = map.array("tilesets"))
   {
      return listed->texts();
   }

   std::vector<std::string> used;

   for (const std::string& name : listed_names(map))
   {
      used.push_back(tileset_of(name));
   }

   std::erase(used, "");
   used = distinct(used);

   std::stable_sort(used.begin(), used.end(), [&](const std::string& a, const std::string& b)
   {
      // A tileset the world does not have (-1) goes last.
      auto rank = [&](const std::string& name) { return static_cast<size_t>(jasper::index_of(world_tilesets, name)); };
      return rank(a) < rank(b);
   });

   return used;
}

std::vector<std::string> names(const json::Object& map, const MetatileNames& metatiles)
{
   return uses_all(map) ? every_metatile(tilesets(map), metatiles) : listed_names(map);
}

int index_of(json::Object& map, const std::string& name, const MetatileNames& metatiles)
{
   const json::Array* listed = map.array("tilesets");

   if (listed != nullptr && !listed->contains(tileset_of(name)))
   {
      std::string offered = listed->empty() ? "none" : join(listed->texts(), ", ");
      throw DocumentError(message(json::repr(name), " is not from one of this map's tilesets (", offered, ")"));
   }

   if (uses_all(map))
   {
      int found = jasper::index_of(names(map, metatiles), name);

      if (found < 0)
      {
         throw DocumentError(message(json::repr(name), " is not a metatile of this map's tilesets"));
      }

      return found;
   }

   json::Array& dictionary = map.array_or_new("metatiles");
   int found = dictionary.index_of(name);

   if (found >= 0)
   {
      return found;
   }

   if (dictionary.size() >= kMaxMetatiles)
   {
      throw DocumentError(message("the map's metatile dictionary is full (", kMaxMetatiles, " entries)"));
   }

   dictionary.add(name);
   return static_cast<int>(dictionary.size()) - 1;
}

void compact(json::Object& map)
{
   const json::Array* dictionary = map.array("metatiles");

   if (dictionary == nullptr)
   {
      return;
   }

   std::set<int64_t> used;
   each_entry(map, [&](int64_t entry) { used.insert(entry); });
   Compacted next = keep_used(*dictionary, used);

   if (next.kept.size() == dictionary->size())
   {
      return;
   }

   map.set("metatiles", std::move(next.kept));

   replace_entries(map, [&](int64_t entry)
   {
      if (entry < 0 || static_cast<size_t>(entry) >= next.new_index.size())
      {
         throw DocumentError(message("the map is damaged: a cell shows metatile ", entry, ", past its dictionary"));
      }

      return *next.new_index[static_cast<size_t>(entry)];
   });
}

void set_tilesets(json::Object& map, const std::vector<std::string>& new_tilesets,
                  const std::vector<std::string>& world_tilesets, const MetatileNames& metatiles)
{
   std::vector<std::string> chosen = distinct(new_tilesets);

   for (const std::string& name : chosen)
   {
      if (!contains(world_tilesets, name))
      {
         throw DocumentError(message("the world has no tileset ", json::repr(name)));
      }
   }

   if (uses_all(map))
   {
      renumber(map, names(map, metatiles), every_metatile(chosen, metatiles));
   }
   else
   {
      compact(map);
      std::set<std::string> painted;

      for (const std::string& name : listed_names(map))
      {
         if (!contains(chosen, tileset_of(name)))
         {
            painted.insert(tileset_of(name));
         }
      }

      if (!painted.empty())
      {
         throw DocumentError(message("metatiles of ", join({painted.begin(), painted.end()}, ", "),
                                     " are still painted on this map; erase them first"));
      }
   }

   map.set("tilesets", json::Array::of(chosen));
}

void set_uses_all(json::Object& map, bool all, const MetatileNames& metatiles)
{
   if (all == uses_all(map))
   {
      return;
   }

   if (!all)
   {
      map.set("metatiles", json::Array::of(names(map, metatiles)));
      compact(map);
      return;
   }

   if (map.array("tilesets") == nullptr)
   {
      throw DocumentError("an \"all\" dictionary needs the map's tilesets (choose them first)");
   }

   renumber(map, listed_names(map), every_metatile(tilesets(map), metatiles));
   map.set("metatiles", kAllMetatiles);
}

// -- behaviors --------------------------------------------------------------------------------------------------------

bool follow(json::Object& map, const std::string& tileset, const std::vector<std::string>& before,
            const MetatileNames& metatiles)
{
   std::vector<std::string> uses = tilesets(map);

   if (!uses_all(map) || !contains(uses, tileset))
   {
      return false;
   }

   auto as_before = [&](const std::string& name) { return name == tileset ? before : metatiles(name); };
   renumber(map, every_metatile(uses, as_before), every_metatile(uses, metatiles));
   return true;
}

void rename_metatile(json::Object& map, const std::string& old_name, const std::string& new_name)
{
   json::Array* listed = map.edit_array("metatiles");
   int index = listed != nullptr ? listed->index_of(old_name) : -1;

   if (index >= 0)
   {
      listed->edit(static_cast<size_t>(index)) = new_name;
   }
}

std::vector<std::string> behaviors(const json::Object& map, const std::vector<std::string>& world_behaviors)
{
   const json::Array* listed = map.array("behaviors");

   if (listed != nullptr && !listed->empty())
   {
      return listed->texts();
   }

   return {world_behaviors.empty() ? std::string(kDefaultBehavior) : world_behaviors.front()};
}

std::string behavior_name(const json::Object& map, int64_t cell, const std::vector<std::string>& world_behaviors)
{
   std::vector<std::string> listed = behaviors(map, world_behaviors);
   size_t index = static_cast<size_t>(attribute_cell::get(cell, AttributeField::Behavior));
   return index < listed.size() ? listed[index] : "?";
}

int behavior_index(json::Object& map, const std::string& name, const std::vector<std::string>& world_behaviors)
{
   if (!contains(world_behaviors, name))
   {
      throw DocumentError(message("the world has no behavior ", json::repr(name)));
   }

   std::vector<std::string> listed = behaviors(map, world_behaviors);

   if (!contains(listed, name))
   {
      if (listed.size() >= kMaxBehaviors)
      {
         throw DocumentError(message("the map's behavior dictionary is full (", kMaxBehaviors, " entries)"));
      }

      listed.push_back(name);
   }

   map.set("behaviors", json::Array::of(listed));
   return jasper::index_of(listed, name);
}

void compact_behaviors(json::Object& map)
{
   const json::Array* listed = map.array("behaviors");

   if (listed == nullptr || listed->size() <= 1)
   {
      return;
   }

   std::set<int64_t> used = {0};

   for (const json::Object* chunk : map_cells::chunks(map))
   {
      each_number(chunk->array("cells"), [&](int64_t cell)
      {
         used.insert(attribute_cell::get(cell, AttributeField::Behavior));
      });
   }

   Compacted next = keep_used(*listed, used);

   if (next.kept.size() == listed->size())
   {
      return;
   }

   map.set("behaviors", std::move(next.kept));

   each_chunk(map, [&](json::Object& chunk)
   {
      replace_numbers(chunk.edit_array("cells"), [&](int64_t cell)
      {
         size_t old = static_cast<size_t>(attribute_cell::get(cell, AttributeField::Behavior));

         if (old >= next.new_index.size())
         {
            throw DocumentError(message("the map is damaged: a cell has behavior ", old, ", past its dictionary"));
         }

         return attribute_cell::with(cell, AttributeField::Behavior, *next.new_index[old]);
      });
   });
}

} // namespace jasper::map_dictionary
