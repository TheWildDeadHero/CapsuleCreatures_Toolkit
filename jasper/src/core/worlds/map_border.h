/// @file
/// A map's border: one repeating pattern per tile layer, shown wherever the map is unpainted.
#pragma once

#include <functional>
#include <optional>
#include <vector>

#include "json/value.h"
#include "worlds/map_dictionary.h"
#include "worlds/map_format.h"
#include "worlds/stamp.h"

namespace jasper
{

/// A copy of a map's border to work on; store() writes it back.
struct MapBorder
{
   /// Per cell of the pattern, rows first: a dictionary index, or nothing where the layer shows nothing.
   using LayerPattern = std::vector<std::optional<int>>;

   int w = 1;         ///< Pattern width, metatiles.
   int h = 1;         ///< Pattern height, metatiles.
   int phase_x = 0;   ///< Columns the pattern is shifted by.
   int phase_y = 0;   ///< Rows the pattern is shifted by.

   /// One pattern per tile layer.
   std::vector<LayerPattern> patterns;

   /// Reads a map's border.
   static MapBorder of(const json::Object& map);

   /// The border's cells.
   CellArea area() const;

   /// The position in a pattern that a map cell shows.
   size_t position_at(Cell cell) const;

   /// Writes the border into a map.
   void store(json::Object& map) const;

   /// @name Changing a map's border (inside its document's edit())
   ///@{

   /// Changes the border's size, keeping the cells that still fit; new cells are empty.
   static void resize(json::Object& map, int new_w, int new_h);

   /// Paints border cells of a layer from a stamp repeated from an anchor (its empty entries paint nothing). Cells
   /// outside the pattern are left out.
   static void paint(json::Object& map, int layer, const std::vector<Cell>& cells, const Stamp& stamp, Cell anchor,
                     const MetatileNames& names);

   /// Clears border cells of a layer.
   static void clear(json::Object& map, int layer, const std::vector<Cell>& cells);
   ///@}
};

} // namespace jasper
