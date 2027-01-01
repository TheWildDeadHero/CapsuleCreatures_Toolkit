/// @file
/// See palette.h.
#include "editing/palette.h"

#include <algorithm>
#include <cmath>

namespace jasper
{

namespace
{

constexpr int kGap = 1;          ///< Pixels between pictures.
constexpr int kSectionGap = 6;   ///< Pixels between tilesets.
constexpr int kStep = PaletteLayout::kPicture + kGap;

} // namespace

PaletteLayout::PaletteLayout(std::vector<PaletteSection> sections, double width) :
   sections_(std::move(sections)), columns_(std::max(1, (static_cast<int>(width) - kGap) / kStep)), height_(0)
{
   int y = kGap;

   for (const PaletteSection& section : sections_)
   {
      int count = static_cast<int>(section.names.size());
      tops_.push_back(y);
      y += count == 0 ? 0 : (count + columns_ - 1) / columns_ * kStep + kSectionGap;
   }

   height_ = std::max(kStep + kGap, y);
}

int PaletteLayout::columns() const
{
   return columns_;
}

int PaletteLayout::height() const
{
   return height_;
}

std::vector<PalettePicture> PaletteLayout::pictures() const
{
   std::vector<PalettePicture> found;

   for (size_t s = 0; s < sections_.size(); s++)
   {
      int index = 0;

      for (const std::string& name : sections_[s].names)
      {
         found.push_back({&name, kGap + index % columns_ * kStep, tops_[s] + index / columns_ * kStep});
         index++;
      }
   }

   return found;
}

std::optional<PalettePosition> PaletteLayout::position_at(double x, double y) const
{
   auto below = std::upper_bound(tops_.begin(), tops_.end(), y, [](double at, int top) { return at < top; });
   int column = static_cast<int>(std::floor((x - kGap) / kStep));

   if (below == tops_.begin() || column < 0 || column >= columns_)
   {
      return std::nullopt;
   }

   size_t section = static_cast<size_t>(below - tops_.begin()) - 1;
   PalettePosition found = {section, column, static_cast<int>((y - tops_[section]) / kStep)};
   return name_at(found) ? std::optional(found) : std::nullopt;
}

std::optional<std::string> PaletteLayout::name_at(const PalettePosition& position) const
{
   const std::vector<std::string>& names = sections_[position.section].names;
   size_t index = static_cast<size_t>(position.row * columns_ + position.column);
   return index < names.size() ? std::optional(names[index]) : std::nullopt;
}

std::optional<Stamp> PaletteLayout::stamp_between(const PalettePosition& a, const PalettePosition& b) const
{
   if (a.section != b.section)
   {
      return std::nullopt;
   }

   CellArea area = CellArea::between({a.column, a.row}, {b.column, b.row});
   std::vector<std::vector<Stamp::Entry>> rows;

   for (int row = area.y; row < area.y + area.h; row++)
   {
      std::vector<Stamp::Entry>& entries = rows.emplace_back();

      for (int column = area.x; column < area.x + area.w; column++)
      {
         entries.push_back(name_at({a.section, column, row}));
      }
   }

   return Stamp(std::move(rows));
}

} // namespace jasper
