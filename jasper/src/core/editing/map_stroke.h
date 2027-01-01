/// @file
/// The cells of one mouse drag.
#pragma once

#include <unordered_set>
#include <vector>

#include "worlds/map_format.h"

namespace jasper
{

/// A drag. Rectangles grow from where it began; every other tool collects the cells the pointer crossed, with none
/// skipped on a fast drag.
class MapStroke
{
public:
   /// Begins a drag.
   MapStroke(Cell start, bool is_rectangle);

   /// The rectangle between the drag's ends.
   CellArea area() const;

   /// The cells, in the order a tool applies them.
   std::vector<Cell> cells() const;

   /// Continues the drag to a cell.
   void extend(Cell cell);

   /// The cells on a line between two cells, both ends included (Bresenham).
   static std::vector<Cell> line(Cell from, Cell to);

private:
   void add(Cell cell);

   std::vector<Cell> path_;
   std::unordered_set<Cell, CellHash> seen_;
   Cell start_;
   Cell last_;
   bool is_rectangle_;
};

} // namespace jasper
