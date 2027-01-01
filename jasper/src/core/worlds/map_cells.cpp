/// @file
/// See map_cells.h.
#include "worlds/map_cells.h"

#include <algorithm>
#include <climits>
#include <unordered_set>

#include "errors.h"
#include "text.h"
#include "worlds/map_layers.h"

namespace jasper::map_cells
{

namespace
{

/// The four neighbours a flood fill spreads to.
constexpr Cell kNeighbours[] = {{1, 0}, {-1, 0}, {0, 1}, {0, -1}};

/// The entry of a grid that holds a cell, or null in a damaged grid.
const json::Value* entry_in(const json::Array* grid, Cell cell)
{
   size_t row = static_cast<size_t>(cell.y & kChunkMask);
   size_t column = static_cast<size_t>(cell.x & kChunkMask);
   const json::Array* cells = grid != nullptr && row < grid->size() ? (*grid)[row].array() : nullptr;
   return cells != nullptr && column < cells->size() ? &(*cells)[column] : nullptr;
}

/// The entry of a grid that holds a cell, for changing it.
json::Value& edit_entry(json::Array* grid, Cell cell)
{
   if (entry_in(grid, cell) == nullptr)
   {
      throw DocumentError(message("the map is damaged: a chunk's grid is not ", kChunk, " x ", kChunk));
   }

   return grid->edit(static_cast<size_t>(cell.y & kChunkMask)).edit_array()->edit(
      static_cast<size_t>(cell.x & kChunkMask));
}

const json::Object* find_chunk(const json::Object& map, Cell cell)
{
   Cell wanted = chunk_of(cell);

   for (const json::Object* chunk : chunks(map))
   {
      if (position(*chunk) == wanted)
      {
         return chunk;
      }
   }

   return nullptr;
}

/// The chunk holding a cell, for changing it (null without one).
json::Object* edit_chunk(json::Object& map, Cell cell)
{
   Cell wanted = chunk_of(cell);
   json::Array* all = map.edit_array("chunks");

   for (size_t i = 0; all != nullptr && i < all->size(); i++)
   {
      const json::Object* chunk = (*all)[i].object();

      if (chunk != nullptr && position(*chunk) == wanted)
      {
         return all->edit(i).edit_object();
      }
   }

   return nullptr;
}

/// The chunk holding a cell, added empty when missing (chunks stay sorted by row, then column).
json::Object& chunk_or_new(json::Object& map, Cell cell)
{
   if (json::Object* found = edit_chunk(map, cell))
   {
      return *found;
   }

   Cell at = chunk_of(cell);
   json::Array grids;

   for (size_t i = 0; i < map_layers::of(map).size(); i++)
   {
      grids.add(empty_grid());
   }

   json::Array& all = map.array_or_new("chunks");
   all.add(json::Object{{"at", json::Array{at.x, at.y}}, {"cells", empty_grid()}, {"layers", std::move(grids)}});

   std::stable_sort(all.edit_all().begin(), all.edit_all().end(), [](const json::Value& a, const json::Value& b)
   {
      Cell first = a.object() != nullptr ? position(*a.object()) : Cell{};
      Cell second = b.object() != nullptr ? position(*b.object()) : Cell{};
      return first.y != second.y ? first.y < second.y : first.x < second.x;
   });

   return *edit_chunk(map, cell);
}

void put_tile(json::Object& chunk, int layer, int layer_count, Cell cell, std::optional<int> tile)
{
   if (tile && !attribute_in(&chunk, cell))
   {
      edit_entry(chunk.edit_array("cells"), cell) = attribute_cell::kDefault;
   }

   edit_entry(&grid(chunk, layer, layer_count), cell) = value(tile);
}

/// Visits the cells connected to the start whose key equals the start's.
/// @param key     (chunk, cell) -> what must be the same
/// @param change  (chunk, cell): changes the cell
template <typename Key, typename Change>
void flood(json::Object& map, Cell start, const Key& key, const Change& change)
{
   std::unordered_map<Cell, json::Object*, CellHash> index;
   json::Array* all = map.edit_array("chunks");

   for (size_t i = 0; all != nullptr && i < all->size(); i++)
   {
      if (json::Object* chunk = all->edit(i).edit_object())
      {
         index[position(*chunk)] = chunk;
      }
   }

   auto first = index.find(chunk_of(start));

   if (first == index.end())
   {
      return;
   }

   const auto wanted = key(*first->second, start);
   std::unordered_set<Cell, CellHash> seen = {start};
   std::vector<Cell> pending = {start};
   int changed = 0;

   while (changed < kFillLimit && !pending.empty())
   {
      Cell cell = pending.back();
      pending.pop_back();
      auto chunk = index.find(chunk_of(cell));

      if (chunk == index.end() || key(*chunk->second, cell) != wanted)
      {
         continue;
      }

      change(*chunk->second, cell);
      changed++;

      for (Cell step : kNeighbours)
      {
         Cell next = {cell.x + step.x, cell.y + step.y};

         if (seen.insert(next).second)
         {
            pending.push_back(next);
         }
      }
   }
}

} // namespace

// -- chunks -----------------------------------------------------------------------------------------------------------

std::vector<const json::Object*> chunks(const json::Object& map)
{
   const json::Array* all = map.array("chunks");
   return all != nullptr ? all->objects() : std::vector<const json::Object*>();
}

Cell position(const json::Object& chunk)
{
   const json::Array* at = chunk.array("at");
   constexpr size_t kAxes = 2;

   if (at == nullptr || at->size() != kAxes || (*at)[0].integer() == nullptr || (*at)[1].integer() == nullptr)
   {
      throw DocumentError("a chunk of the map has no position");
   }

   return {static_cast<int>(*(*at)[0].integer()), static_cast<int>(*(*at)[1].integer())};
}

ChunkIndex chunk_index(const json::Object& map)
{
   ChunkIndex found;

   for (const json::Object* chunk : chunks(map))
   {
      found[position(*chunk)] = chunk;
   }

   return found;
}

std::optional<CellArea> bounds(const json::Object& map)
{
   Cell lowest = {INT_MAX, INT_MAX};
   Cell highest = {INT_MIN, INT_MIN};
   std::vector<const json::Object*> all = chunks(map);

   if (all.empty())
   {
      return std::nullopt;
   }

   for (const json::Object* chunk : all)
   {
      Cell at = position(*chunk);
      lowest = {std::min(lowest.x, at.x), std::min(lowest.y, at.y)};
      highest = {std::max(highest.x, at.x), std::max(highest.y, at.y)};
   }

   CellArea span = CellArea::between(lowest, highest);
   return CellArea{span.x * kChunk, span.y * kChunk, span.w * kChunk, span.h * kChunk};
}

void trim(json::Object& map)
{
   auto is_empty_row = [](const json::Value& row)
   {
      const json::Array* cells = row.array();
      return cells == nullptr || std::all_of(cells->begin(), cells->end(), [](const auto& v) { return v.is_null(); });
   };

   std::erase_if(map.array_or_new("chunks").edit_all(), [&](const json::Value& value)
   {
      const json::Object* chunk = value.object();
      const json::Array* rows = chunk != nullptr ? chunk->array("cells") : nullptr;
      return rows != nullptr && std::all_of(rows->begin(), rows->end(), is_empty_row);
   });
}

json::Array empty_grid()
{
   return json::Array::repeat(json::Array::repeat(nullptr, kChunk), kChunk);
}

json::Array& grid(json::Object& chunk, int layer, int layer_count)
{
   json::Array& grids = chunk.array_or_new("layers");

   while (static_cast<int>(grids.size()) < layer_count)
   {
      grids.add(empty_grid());
   }

   json::Value& found = grids.edit(static_cast<size_t>(layer));

   // A layer that shows nothing in the chunk may be stored as null.
   if (found.array() == nullptr)
   {
      found = empty_grid();
   }

   return *found.edit_array();
}

// -- reading ----------------------------------------------------------------------------------------------------------

std::optional<int> index(const json::Value& value)
{
   const int64_t* number = value.integer();
   return number != nullptr ? std::optional(static_cast<int>(*number)) : std::nullopt;
}

json::Value value(std::optional<int> index)
{
   return index ? json::Value(*index) : json::Value();
}

std::optional<int64_t> attribute_in(const json::Object* chunk, Cell cell)
{
   const json::Value* found = chunk != nullptr ? entry_in(chunk->array("cells"), cell) : nullptr;
   const int64_t* number = found != nullptr ? found->integer() : nullptr;
   return number != nullptr ? std::optional(*number) : std::nullopt;
}

std::optional<int> tile_in(const json::Object* chunk, int layer, Cell cell)
{
   const json::Array* grids = chunk != nullptr ? chunk->array("layers") : nullptr;

   if (grids == nullptr || static_cast<size_t>(layer) >= grids->size())
   {
      return std::nullopt;
   }

   const json::Value* found = entry_in((*grids)[static_cast<size_t>(layer)].array(), cell);
   return found != nullptr ? index(*found) : std::nullopt;
}

std::optional<int64_t> get_attribute(const json::Object& map, Cell cell)
{
   return attribute_in(find_chunk(map, cell), cell);
}

std::optional<int> get_tile(const json::Object& map, int layer, Cell cell)
{
   return tile_in(find_chunk(map, cell), layer, cell);
}

bool is_painted(const json::Object& map, Cell cell)
{
   return get_attribute(map, cell).has_value();
}

// -- painting ---------------------------------------------------------------------------------------------------------

void paint(json::Object& map, int layer, Cell cell, std::optional<int> tile)
{
   map_layers::check_layer(map, layer);
   int layer_count = static_cast<int>(map_layers::of(map).size());
   json::Object* chunk = tile ? &chunk_or_new(map, cell) : edit_chunk(map, cell);

   if (chunk != nullptr)
   {
      put_tile(*chunk, layer, layer_count, cell, tile);
   }
}

void paint_all(json::Object& map, int layer, const std::vector<Cell>& cells, const Pattern& pattern)
{
   for (Cell cell : cells)
   {
      if (std::optional<int> tile = pattern(cell))
      {
         paint(map, layer, cell, tile);
      }
   }
}

void erase(json::Object& map, Cell cell)
{
   json::Object* chunk = edit_chunk(map, cell);

   if (chunk == nullptr)
   {
      return;
   }

   edit_entry(chunk->edit_array("cells"), cell) = nullptr;
   json::Array* grids = chunk->edit_array("layers");

   for (size_t i = 0; grids != nullptr && i < grids->size(); i++)
   {
      if (json::Array* found = grids->edit(i).edit_array())
      {
         edit_entry(found, cell) = nullptr;
      }
   }
}

void set_attribute(json::Object& map, Cell cell, AttributeField field, int64_t new_value)
{
   if (std::optional<int64_t> old = get_attribute(map, cell))
   {
      int64_t changed = attribute_cell::with(*old, field, new_value);
      edit_entry(edit_chunk(map, cell)->edit_array("cells"), cell) = changed;
   }
}

void fill(json::Object& map, int layer, Cell start, const Pattern& pattern, bool single)
{
   map_layers::check_layer(map, layer);
   int layer_count = static_cast<int>(map_layers::of(map).size());

   auto key = [&](const json::Object& chunk, Cell cell)
   {
      return std::pair(attribute_in(&chunk, cell).has_value(), tile_in(&chunk, layer, cell));
   };

   // One metatile over an area already showing it changes nothing.
   const json::Object* first = find_chunk(map, start);

   if (single && first != nullptr && key(*first, start) == std::pair(true, pattern(start)))
   {
      return;
   }

   flood(map, start, key, [&](json::Object& chunk, Cell cell)
   {
      if (std::optional<int> tile = pattern(cell))
      {
         put_tile(chunk, layer, layer_count, cell, tile);
      }
   });
}

void fill_attribute(json::Object& map, Cell start, AttributeField field, int64_t new_value)
{
   std::optional<int64_t> old = get_attribute(map, start);

   if (!old || attribute_cell::get(*old, field) == new_value)
   {
      return;
   }

   auto key = [&](const json::Object& chunk, Cell cell) -> std::optional<int64_t>
   {
      std::optional<int64_t> found = attribute_in(&chunk, cell);
      return found ? std::optional(attribute_cell::get(*found, field)) : std::nullopt;
   };

   flood(map, start, key, [&](json::Object& chunk, Cell cell)
   {
      int64_t changed = attribute_cell::with(*attribute_in(&chunk, cell), field, new_value);
      edit_entry(chunk.edit_array("cells"), cell) = changed;
   });
}

} // namespace jasper::map_cells
