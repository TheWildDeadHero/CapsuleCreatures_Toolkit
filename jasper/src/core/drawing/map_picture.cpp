/// @file
/// See map_picture.h.
#include "drawing/map_picture.h"

#include <algorithm>
#include <utility>
#include <vector>

namespace jasper::map_picture
{

namespace
{

constexpr int kTilesPerSide = 2;

void draw_entry(PixelImage& image, int left, int top, const Colors& colors, int entry)
{
   size_t index = static_cast<size_t>(entry & kEntryTileMask);
   size_t bank = static_cast<size_t>(entry >> kEntryBankShift);

   // An entry may name a tile no tileset of the map places: VRAM is blank there.
   if (index >= colors.tiles.size())
   {
      return;
   }

   const Tile& tile = colors.tiles[index];

   for (int y = 0; y < Tile::kSize; y++)
   {
      for (int x = 0; x < Tile::kSize; x++)
      {
         int color = tile.pixel(x, y, entry);

         if (color != 0)
         {
            Color5 shown = bank < colors.palettes.size() ? colors.palettes[bank][static_cast<size_t>(color - 1)]
                                                      : kMissingColor;
            image.set(static_cast<size_t>((top + y) * image.w + left + x), shown.expanded());
         }
      }
   }
}

} // namespace

std::vector<size_t> back_to_front(const CompiledMap& map)
{
   std::vector<size_t> order;

   for (size_t i = 0; i < map.layers.size(); i++)
   {
      order.push_back(i);
   }

   std::sort(order.begin(), order.end(), [&](size_t a, size_t b)
   {
      return std::pair(map.layers[a].priority, map.layers[a].bg) > std::pair(map.layers[b].priority, map.layers[b].bg);
   });

   return order;
}

PixelImage render(const CompiledMap& map, const CellArea& area, const Changes& changes)
{
   Colors colors = {changes.tiles != nullptr ? *changes.tiles : map.tiles, map.palettes};
   PixelImage image = PixelImage::blank(area.w * kMetatile, area.h * kMetatile);
   Rgb backdrop = map.backdrop.expanded();

   for (size_t pixel = 0; pixel < image.count(); pixel++)
   {
      image.set(pixel, backdrop);
   }

   std::vector<size_t> order = back_to_front(map);

   for (Cell cell : area.cells())
   {
      for (size_t layer : order)
      {
         auto shown = std::ranges::find_if(changes.cells, [&](const ShownCell& changed)
         {
            return changed.cell == cell && changed.layer == layer;
         });
         uint16_t id = map.metatile_at(layer, cell);
         const Entries* entries = shown != changes.cells.end() ? (shown->entries ? &*shown->entries : nullptr)
                                : id < map.metatiles.size()    ? &map.metatiles[id] : nullptr;

         if (entries != nullptr)
         {
            draw_metatile(image, (cell.x - area.x) * kMetatile, (cell.y - area.y) * kMetatile, colors, *entries);
         }
      }
   }

   return image;
}

void draw_metatile(PixelImage& image, int left, int top, const Colors& colors, const Entries& entries)
{
   for (int i = 0; i < kMetatileTiles; i++)
   {
      draw_entry(image, left + i % kTilesPerSide * Tile::kSize, top + i / kTilesPerSide * Tile::kSize, colors,
                 entries[static_cast<size_t>(i)]);
   }
}

} // namespace jasper::map_picture
