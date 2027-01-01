/// @file
/// See map_border.h.
#include "worlds/map_border.h"

#include <algorithm>

#include "errors.h"
#include "text.h"
#include "worlds/map_cells.h"
#include "worlds/map_layers.h"

namespace jasper
{

namespace
{

/// The first two whole numbers of a list, or a default for both.
std::pair<int, int> pair_in(const json::Object* border, std::string_view key, int missing)
{
   const json::Array* values = border != nullptr ? border->array(key) : nullptr;

   if (values == nullptr || values->size() < kPairSize || (*values)[0].integer() == nullptr ||
       (*values)[1].integer() == nullptr)
   {
      return {missing, missing};
   }

   return {static_cast<int>(*(*values)[0].integer()), static_cast<int>(*(*values)[1].integer())};
}

/// Changes border cells of a layer.
/// @param entry  (cell, what it shows) -> what it shows afterwards
template <typename Entry>
void change(json::Object& map, int layer, const std::vector<Cell>& cells, const Entry& entry)
{
   map_layers::check_layer(map, layer);
   MapBorder border = MapBorder::of(map);
   MapBorder::LayerPattern& pattern = border.patterns[static_cast<size_t>(layer)];

   for (Cell cell : cells)
   {
      if (border.area().contains(cell))
      {
         std::optional<int>& shown = pattern[static_cast<size_t>(cell.y * border.w + cell.x)];
         shown = entry(cell, shown);
      }
   }

   border.store(map);
   map_dictionary::compact(map);
}

} // namespace

MapBorder MapBorder::of(const json::Object& map)
{
   const json::Object* stored = map.child("border");
   MapBorder border;
   std::tie(border.w, border.h) = pair_in(stored, "size", 1);
   std::tie(border.phase_x, border.phase_y) = pair_in(stored, "phase", 0);

   // A damaged size must not ask for memory without end; the compiler reports it.
   border.w = std::clamp(border.w, 1, kMaxBorderSize);
   border.h = std::clamp(border.h, 1, kMaxBorderSize);
   const json::Array* layers = stored != nullptr ? stored->array("layers") : nullptr;

   for (size_t layer = 0; layer < map_layers::of(map).size(); layer++)
   {
      LayerPattern pattern(static_cast<size_t>(border.w * border.h));
      const json::Array* cells = layers != nullptr && layer < layers->size() ? (*layers)[layer].array() : nullptr;

      for (size_t i = 0; cells != nullptr && i < std::min(pattern.size(), cells->size()); i++)
      {
         pattern[i] = map_cells::index((*cells)[i]);
      }

      border.patterns.push_back(std::move(pattern));
   }

   return border;
}

CellArea MapBorder::area() const
{
   return {0, 0, w, h};
}

size_t MapBorder::position_at(Cell cell) const
{
   return static_cast<size_t>(wrap(cell.y + phase_y, h) * w + wrap(cell.x + phase_x, w));
}

void MapBorder::store(json::Object& map) const
{
   json::Array layers;

   for (const LayerPattern& pattern : patterns)
   {
      json::Array cells;

      for (std::optional<int> tile : pattern)
      {
         cells.add(map_cells::value(tile));
      }

      layers.add(std::move(cells));
   }

   json::Object border = {{"size", json::Array{w, h}}, {"layers", std::move(layers)}};

   // A smaller border may wrap the phase to nothing, which is not written.
   int x = wrap(phase_x, w);
   int y = wrap(phase_y, h);

   if (x != 0 || y != 0)
   {
      border.set("phase", json::Array{x, y});
   }

   map.set("border", std::move(border));
}

void MapBorder::resize(json::Object& map, int new_w, int new_h)
{
   if (new_w < 1 || new_w > kMaxBorderSize || new_h < 1 || new_h > kMaxBorderSize)
   {
      throw DocumentError(message("the border is 1-", kMaxBorderSize, " x 1-", kMaxBorderSize, " metatiles"));
   }

   MapBorder old = of(map);
   MapBorder resized = old;
   resized.w = new_w;
   resized.h = new_h;

   for (size_t layer = 0; layer < old.patterns.size(); layer++)
   {
      LayerPattern& pattern = resized.patterns[layer];
      pattern.assign(static_cast<size_t>(new_w * new_h), std::nullopt);

      for (Cell cell : resized.area().cells())
      {
         if (old.area().contains(cell))
         {
            pattern[static_cast<size_t>(cell.y * new_w + cell.x)] =
               old.patterns[layer][static_cast<size_t>(cell.y * old.w + cell.x)];
         }
      }
   }

   resized.store(map);
   map_dictionary::compact(map);
}

void MapBorder::paint(json::Object& map, int layer, const std::vector<Cell>& cells, const Stamp& stamp, Cell anchor,
                      const MetatileNames& names)
{
   change(map, layer, cells, [&](Cell cell, std::optional<int> old) -> std::optional<int>
   {
      const Stamp::Entry& name = stamp.at(anchor, cell);
      return name ? std::optional(map_dictionary::index_of(map, *name, names)) : old;
   });
}

void MapBorder::clear(json::Object& map, int layer, const std::vector<Cell>& cells)
{
   change(map, layer, cells, [](Cell, std::optional<int>) { return std::nullopt; });
}

} // namespace jasper
