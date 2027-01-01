/// @file
/// See map_overview.h.
#include "drawing/map_overview.h"

#include <map>

#include "drawing/map_picture.h"

namespace jasper::map_overview
{

namespace
{

struct Average
{
   Rgb color;
   int strength;   ///< How much of the metatile its opaque pixels cover, out of PixelImage::kOpaque.
};

Average average_of(const CompiledMap& map, const map_picture::Entries& entries)
{
   PixelImage picture = PixelImage::blank(map_picture::kMetatile, map_picture::kMetatile);
   map_picture::draw_metatile(picture, 0, 0, {map.tiles, map.palettes}, entries);
   int r = 0;
   int g = 0;
   int b = 0;
   int opaque = 0;

   for (size_t at = 0; at < picture.rgba.size(); at += PixelImage::kPixelBytes)
   {
      if (picture.rgba[at + PixelImage::kAlpha] != 0)
      {
         r += picture.rgba[at];
         g += picture.rgba[at + PixelImage::kGreen];
         b += picture.rgba[at + PixelImage::kBlue];
         opaque++;
      }
   }

   if (opaque == 0)
   {
      return {{}, 0};
   }

   return {{static_cast<uint8_t>(r / opaque), static_cast<uint8_t>(g / opaque), static_cast<uint8_t>(b / opaque)},
           opaque * PixelImage::kOpaque / static_cast<int>(picture.count())};
}

} // namespace

PixelImage draw(const CompiledMap& map)
{
   CellArea area = {map.grid.x * kChunk, map.grid.y * kChunk, map.grid.w * kChunk, map.grid.h * kChunk};
   PixelImage image = PixelImage::blank(area.w, area.h);
   std::vector<size_t> order = map_picture::back_to_front(map);
   std::map<uint16_t, Average> averages;
   size_t pixel = 0;

   for (Cell cell : area.cells())
   {
      image.set(pixel, map.backdrop.expanded());

      for (size_t layer : order)
      {
         uint16_t id = map.metatile_at(layer, cell);

         if (id >= map.metatiles.size())
         {
            continue;
         }

         auto found = averages.find(id);

         if (found == averages.end())
         {
            found = averages.emplace(id, average_of(map, map.metatiles[id])).first;
         }

         blend(image, pixel, found->second.color, found->second.strength);
      }

      pixel++;
   }

   return image;
}

void blend(PixelImage& image, size_t pixel, Rgb color, int strength)
{
   size_t at = pixel * PixelImage::kPixelBytes;
   const uint8_t channels[] = {color.r, color.g, color.b};

   for (uint8_t channel : channels)
   {
      int before = image.rgba[at];
      image.rgba[at] = static_cast<uint8_t>((before * (PixelImage::kOpaque - strength) + channel * strength) /
                                            PixelImage::kOpaque);
      at++;
   }

   image.rgba[at] = PixelImage::kOpaque;
}

} // namespace jasper::map_overview
