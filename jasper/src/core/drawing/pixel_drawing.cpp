/// @file
/// See pixel_drawing.h.
#include "drawing/pixel_drawing.h"

#include <algorithm>
#include <cmath>
#include <cstdlib>

#include "errors.h"

namespace jasper::pixel_drawing
{

namespace
{

/// The cell of a letter, or null.
const FontSheet::Cell* cell_of(const PageFont& font, char letter)
{
   try
   {
      CodePage::Codes codes = font.page->encode(std::string(1, letter), "letter", {});
      auto found = codes.empty() ? font.glyphs.end() : font.glyphs.find(codes.front());
      return found != font.glyphs.end() ? &found->second : nullptr;
   }
   catch (const StudioError&)
   {
      return nullptr;
   }
}

} // namespace

void fill(PixelImage& image, const Area& area, Rgb color)
{
   for (int y = std::max(0, area.top); y < std::min(image.h, area.top + area.h); y++)
   {
      for (int x = std::max(0, area.left); x < std::min(image.w, area.left + area.w); x++)
      {
         image.set(static_cast<size_t>(y) * static_cast<size_t>(image.w) + static_cast<size_t>(x), color);
      }
   }
}

void frame(PixelImage& image, const Area& area, Rgb color)
{
   fill(image, {area.left, area.top, area.w, 1}, color);
   fill(image, {area.left, area.top + area.h - 1, area.w, 1}, color);
   fill(image, {area.left, area.top, 1, area.h}, color);
   fill(image, {area.left + area.w - 1, area.top, 1, area.h}, color);
}

void line(PixelImage& image, int from_x, int from_y, int to_x, int to_y, Rgb color)
{
   int steps = std::max({1, std::abs(to_x - from_x), std::abs(to_y - from_y)});
   auto at = [steps](int from, int to, int step)
   {
      return from + static_cast<int>(std::lround(static_cast<double>(to - from) * step / steps));
   };

   for (int i = 0; i <= steps; i++)
   {
      fill(image, {at(from_x, to_x, i), at(from_y, to_y, i), 1, 1}, color);
   }
}

void write(PixelImage& image, const PageFont& font, int left, int top, const std::string& text, Rgb color,
           std::optional<int> end)
{
   constexpr int kCell = static_cast<int>(FontSheet::kCell);
   int right = std::min(image.w, end.value_or(image.w));

   for (char letter : text)
   {
      if (left >= right)
      {
         return;
      }

      if (const FontSheet::Cell* cell = cell_of(font, letter))
      {
         for (int i = 0; i < kCell * kCell; i++)
         {
            int x = i % kCell;
            int y = i / kCell;

            if ((*cell)[static_cast<size_t>(y)][static_cast<size_t>(x)] == FontSheet::Pixel::Ink && left + x < right)
            {
               fill(image, {left + x, top + y, 1, 1}, color);
            }
         }
      }

      left += kCell;
   }
}

} // namespace jasper::pixel_drawing
