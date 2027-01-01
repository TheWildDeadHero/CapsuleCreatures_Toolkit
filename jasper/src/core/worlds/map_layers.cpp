/// @file
/// See map_layers.h.
#include "worlds/map_layers.h"

#include <algorithm>
#include <numeric>

#include "errors.h"
#include "text.h"
#include "worlds/map_border.h"
#include "worlds/map_cells.h"
#include "worlds/map_dictionary.h"
#include "worlds/map_format.h"

namespace jasper::map_layers
{

namespace
{

void check_free(const json::Object& map, int new_bg)
{
   if (new_bg < 0 || new_bg > kMaxBg)
   {
      throw DocumentError(message("backgrounds are BG0-BG", kMaxBg));
   }

   std::vector<int> free = free_bgs(map);

   if (std::find(free.begin(), free.end(), new_bg) == free.end())
   {
      throw DocumentError(message("BG", new_bg, " already holds a layer"));
   }
}

/// A tile layer's object, for changing it.
json::Object& edit_layer(json::Object& map, int layer)
{
   json::Array& all = *map.edit_array("layers");
   int seen = 0;

   for (size_t i = 0; i < all.size(); i++)
   {
      if (all[i].object() != nullptr && seen++ == layer)
      {
         return *all.edit(i).edit_object();
      }
   }

   throw DocumentError(message("the map has no layer ", layer));
}

/// Runs a change on every chunk of a map.
template <typename Change>
void each_chunk(json::Object& map, const Change& change)
{
   json::Array* all = map.edit_array("chunks");

   for (size_t i = 0; all != nullptr && i < all->size(); i++)
   {
      if (json::Object* chunk = all->edit(i).edit_object())
      {
         change(*chunk);
      }
   }
}

} // namespace

std::vector<const json::Object*> of(const json::Object& map)
{
   const json::Array* all = map.array("layers");
   return all != nullptr ? all->objects() : std::vector<const json::Object*>();
}

int bg(const json::Object& layer)
{
   return static_cast<int>(layer.integer("bg", 0));
}

int priority(const json::Object& layer)
{
   return static_cast<int>(layer.integer("priority", bg(layer)));
}

std::string purpose(const json::Object& layer)
{
   return layer.text_or("purpose", kDefaultPurpose);
}

std::vector<int> draw_order(const json::Object& map)
{
   std::vector<const json::Object*> layers = of(map);
   std::vector<int> order(layers.size());
   std::iota(order.begin(), order.end(), 0);

   std::stable_sort(order.begin(), order.end(), [&](int a, int b)
   {
      const json::Object& first = *layers[static_cast<size_t>(a)];
      const json::Object& second = *layers[static_cast<size_t>(b)];
      return std::pair(priority(first), bg(first)) > std::pair(priority(second), bg(second));
   });

   return order;
}

std::vector<int> free_bgs(const json::Object& map)
{
   std::vector<const json::Object*> layers = of(map);
   std::vector<int> free;

   for (int candidate = 0; candidate < kMaxLayers; candidate++)
   {
      if (std::none_of(layers.begin(), layers.end(), [&](const auto* layer) { return bg(*layer) == candidate; }))
      {
         free.push_back(candidate);
      }
   }

   return free;
}

std::string label(const json::Object& layer)
{
   return message("BG", bg(layer), " ", purpose(layer), " (priority ", priority(layer), ")");
}

int add(json::Object& map, int new_bg)
{
   check_free(map, new_bg);
   MapBorder border = MapBorder::of(map);
   json::Array& layers = map.array_or_new("layers");
   layers.add(json::Object{{"bg", new_bg}, {"priority", new_bg}, {"content", kLayerContent},
                           {"purpose", kDefaultPurpose}});

   int count = static_cast<int>(layers.size());
   each_chunk(map, [&](json::Object& chunk) { map_cells::grid(chunk, count - 1, count); });

   border.patterns.emplace_back(static_cast<size_t>(border.w * border.h));
   border.store(map);
   return count - 1;
}

void remove(json::Object& map, int layer)
{
   check_layer(map, layer);
   MapBorder border = MapBorder::of(map);
   map.edit_array("layers")->remove_at(static_cast<size_t>(layer));

   each_chunk(map, [&](json::Object& chunk)
   {
      json::Array* grids = chunk.edit_array("layers");

      if (grids != nullptr && static_cast<size_t>(layer) < grids->size())
      {
         grids->remove_at(static_cast<size_t>(layer));
      }
   });

   border.patterns.erase(border.patterns.begin() + layer);
   border.store(map);
   map_dictionary::compact(map);
}

void set(json::Object& map, int layer, int new_bg, int new_priority, const std::string& new_purpose)
{
   check_layer(map, layer);

   if (new_bg != bg(*of(map)[static_cast<size_t>(layer)]))
   {
      check_free(map, new_bg);
      edit_layer(map, layer).set("bg", new_bg);
   }

   if (new_priority < 0 || new_priority > kMaxPriority)
   {
      throw DocumentError(message("priority is 0-", kMaxPriority));
   }

   if (std::find(kPurposes.begin(), kPurposes.end(), new_purpose) == kPurposes.end())
   {
      throw DocumentError("purpose is one of " +
                          join(std::vector<std::string>(kPurposes.begin(), kPurposes.end()), ", "));
   }

   json::Object& changed = edit_layer(map, layer);
   changed.set("priority", new_priority);
   changed.set("purpose", new_purpose);
}

bool is_used(const json::Object& map, int layer)
{
   for (const json::Object* chunk : map_cells::chunks(map))
   {
      for (Cell cell : CellArea{0, 0, kChunk, kChunk}.cells())
      {
         if (map_cells::tile_in(chunk, layer, cell))
         {
            return true;
         }
      }
   }

   return false;
}

void check_layer(const json::Object& map, int layer)
{
   if (layer < 0 || static_cast<size_t>(layer) >= of(map).size())
   {
      throw DocumentError(message("the map has no layer ", layer));
   }
}

} // namespace jasper::map_layers
