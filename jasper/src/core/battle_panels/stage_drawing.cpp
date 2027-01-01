/// @file
/// See stage_drawing.h.
#include "battle_panels/stage_drawing.h"

#include <algorithm>

#include "battles/previews/presenter_preview.h"

namespace jasper::battle_edits::views::stage_drawing
{

namespace
{

using presenter_previews::kOpaque;

constexpr int kBattlerBox = 64;
constexpr int kHalfBox = kBattlerBox / 2;
constexpr int kStandMark = 4;
constexpr int kStandSize = (kStandMark * 2) + 1;
constexpr Rgb kScreen = {0x30, 0x38, 0x4A};
constexpr Rgb kBattler = {0x80, 0x90, 0xB0};
constexpr Rgb kStand = {0xF0, 0xD0, 0x60};

void outline(PixelImage& image, int x, int y)
{
   constexpr int kLast = kBattlerBox - 1;
   fill(image, {x, y, kBattlerBox, 1}, kBattler, kOpaque);
   fill(image, {x, y + kLast, kBattlerBox, 1}, kBattler, kOpaque);
   fill(image, {x, y, 1, kBattlerBox}, kBattler, kOpaque);
   fill(image, {x + kLast, y, 1, kBattlerBox}, kBattler, kOpaque);
}

} // namespace

PixelImage of(const Places& layout, const Places& stands)
{
   PixelImage image = PixelImage::blank(presenter_previews::kScreenWidth, presenter_previews::kScreenHeight);
   fill(image, {0, 0, image.w, image.h}, kScreen, kOpaque);

   for (const auto& [x, y] : layout)
   {
      outline(image, static_cast<int>(x) - kHalfBox, static_cast<int>(y) - kHalfBox);
   }

   for (const auto& [x, y] : stands)
   {
      fill(image, {static_cast<int>(x) - kStandMark, static_cast<int>(y), kStandSize, 1}, kStand, kOpaque);
      fill(image, {static_cast<int>(x), static_cast<int>(y) - kStandMark, 1, kStandSize}, kStand, kOpaque);
   }

   return image;
}

void fill(PixelImage& image, const Area& area, Rgb color, int weight)
{
   auto mixed = [&image, weight](size_t pixel, size_t channel, uint8_t over)
   {
      int under = image.rgba.at((pixel * PixelImage::kPixelBytes) + channel);
      return static_cast<uint8_t>(((over * weight) + (under * (kOpaque - weight))) / kOpaque);
   };

   for (int y = std::max(0, area.top); y < std::min(image.h, area.top + area.h); y++)
   {
      for (int x = std::max(0, area.left); x < std::min(image.w, area.left + area.w); x++)
      {
         size_t pixel = static_cast<size_t>((y * image.w) + x);
         image.set(pixel, {mixed(pixel, 0, color.r), mixed(pixel, PixelImage::kGreen, color.g),
                           mixed(pixel, PixelImage::kBlue, color.b)});
      }
   }
}

} // namespace jasper::battle_edits::views::stage_drawing
