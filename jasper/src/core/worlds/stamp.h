/// @file
/// Metatiles painted together.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "worlds/map_format.h"

namespace jasper
{

/// Rows of "tileset/metatile" names, all rows the same length. An empty entry leaves its cell alone.
class Stamp
{
public:
   using Entry = std::optional<std::string>;

   /// A stamp of several metatiles.
   explicit Stamp(std::vector<std::vector<Entry>> rows);

   /// A stamp of one metatile.
   explicit Stamp(const std::string& name);

   int w() const;
   int h() const;

   /// Whether it is one cell large.
   bool is_single() const;

   /// The names in it, row by row.
   std::vector<std::string> names() const;

   const Entry& entry(int column, int row) const;

   /// The entry that lands on a cell when the stamp repeats from an anchor, so repeats line up.
   const Entry& at(Cell anchor, Cell cell) const;

   /// The cells one stamp covers with its top-left entry on a cell (empty entries left out).
   std::vector<Cell> cells_at(Cell corner) const;

private:
   std::vector<std::vector<Entry>> rows_;
};

} // namespace jasper
