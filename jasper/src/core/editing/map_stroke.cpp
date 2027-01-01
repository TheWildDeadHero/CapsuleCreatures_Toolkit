/// @file
/// See map_stroke.h.
#include "editing/map_stroke.h"

#include <cstdlib>

namespace jasper
{

namespace
{

int sign(int number)
{
   return (number > 0) - (number < 0);
}

} // namespace

MapStroke::MapStroke(Cell start, bool is_rectangle) : start_(start), last_(start), is_rectangle_(is_rectangle)
{
   add(start);
}

CellArea MapStroke::area() const
{
   return CellArea::between(start_, last_);
}

std::vector<Cell> MapStroke::cells() const
{
   return is_rectangle_ ? area().cells() : path_;
}

void MapStroke::extend(Cell cell)
{
   for (Cell crossed : line(last_, cell))
   {
      add(crossed);
   }

   last_ = cell;
}

std::vector<Cell> MapStroke::line(Cell from, Cell to)
{
   int dx = std::abs(to.x - from.x);
   int dy = -std::abs(to.y - from.y);
   int step_x = sign(to.x - from.x);
   int step_y = sign(to.y - from.y);
   int error = dx + dy;
   std::vector<Cell> cells = {from};

   while (cells.back() != to)
   {
      Cell at = cells.back();

      // Twice the error decides, so halves need no fractions.
      int doubled = error + error;

      if (doubled >= dy)
      {
         error += dy;
         at.x += step_x;
      }

      if (doubled <= dx)
      {
         error += dx;
         at.y += step_y;
      }

      cells.push_back(at);
   }

   return cells;
}

void MapStroke::add(Cell cell)
{
   if (seen_.insert(cell).second)
   {
      path_.push_back(cell);
   }
}

} // namespace jasper
