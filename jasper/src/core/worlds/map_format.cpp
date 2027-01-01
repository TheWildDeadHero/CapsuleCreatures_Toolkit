/// @file
/// See map_format.h.
#include "worlds/map_format.h"

#include <algorithm>
#include <cstdlib>

#include "errors.h"
#include "text.h"

namespace jasper
{

CellArea CellArea::between(Cell a, Cell b)
{
   return {std::min(a.x, b.x), std::min(a.y, b.y), std::abs(a.x - b.x) + 1, std::abs(a.y - b.y) + 1};
}

std::vector<Cell> CellArea::cells() const
{
   std::vector<Cell> found;
   found.reserve(static_cast<size_t>(std::max(0, w)) * static_cast<size_t>(std::max(0, h)));

   for (int row = y; row < y + h; row++)
   {
      for (int column = x; column < x + w; column++)
      {
         found.push_back({column, row});
      }
   }

   return found;
}

bool CellArea::contains(Cell cell) const
{
   return cell.x >= x && cell.x < x + w && cell.y >= y && cell.y < y + h;
}

namespace attribute_cell
{

namespace
{

/// Where a field is in the cell.
struct Layout
{
   int64_t highest;         ///< Its highest value, which is also its mask.
   int shift;               ///< Its lowest bit.
   std::string_view name;   ///< Its name.
};

/// In AttributeField order.
constexpr std::array<Layout, kAttributeFields.size()> kLayout = {{
   {0x3, 16, "collision"},
   {0xF, 18, "elevation"},
   {0xFF, 0, "behavior"},
   {0x1, 22, "encounter"},
   {0xF, 23, "slot"},
   {0xFF, 8, "env"},
}};

const Layout& layout_of(AttributeField field)
{
   return kLayout[static_cast<size_t>(field)];
}

} // namespace

int64_t highest(AttributeField field)
{
   return layout_of(field).highest;
}

std::string_view name(AttributeField field)
{
   return layout_of(field).name;
}

int64_t get(int64_t cell, AttributeField field)
{
   const Layout& layout = layout_of(field);
   return (cell >> layout.shift) & layout.highest;
}

int64_t with(int64_t cell, AttributeField field, int64_t value)
{
   const Layout& layout = layout_of(field);

   if (value < 0 || value > layout.highest)
   {
      throw DocumentError(message(layout.name, " is 0-", layout.highest));
   }

   return (cell & ~(layout.highest << layout.shift)) | value << layout.shift;
}

} // namespace attribute_cell

} // namespace jasper
