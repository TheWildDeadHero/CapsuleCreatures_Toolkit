/// @file
/// See stamp.h.
#include "worlds/stamp.h"

#include <algorithm>

#include "errors.h"

namespace jasper
{

Stamp::Stamp(std::vector<std::vector<Entry>> rows) : rows_(std::move(rows))
{
   if (rows_.empty() || rows_.front().empty() ||
       std::any_of(rows_.begin(), rows_.end(), [&](const auto& row) { return row.size() != rows_.front().size(); }))
   {
      throw DocumentError("a stamp needs rows of the same length");
   }
}

Stamp::Stamp(const std::string& name) : rows_{{name}}
{
}

int Stamp::w() const
{
   return static_cast<int>(rows_.front().size());
}

int Stamp::h() const
{
   return static_cast<int>(rows_.size());
}

bool Stamp::is_single() const
{
   return w() == 1 && h() == 1;
}

std::vector<std::string> Stamp::names() const
{
   std::vector<std::string> found;

   for (const auto& row : rows_)
   {
      for (const Entry& entry : row)
      {
         if (entry)
         {
            found.push_back(*entry);
         }
      }
   }

   return found;
}

const Stamp::Entry& Stamp::entry(int column, int row) const
{
   return rows_[static_cast<size_t>(row)][static_cast<size_t>(column)];
}

const Stamp::Entry& Stamp::at(Cell anchor, Cell cell) const
{
   return entry(wrap(cell.x - anchor.x, w()), wrap(cell.y - anchor.y, h()));
}

std::vector<Cell> Stamp::cells_at(Cell corner) const
{
   std::vector<Cell> covered = CellArea{corner.x, corner.y, w(), h()}.cells();
   std::erase_if(covered, [&](Cell cell) { return !at(corner, cell); });
   return covered;
}

} // namespace jasper
