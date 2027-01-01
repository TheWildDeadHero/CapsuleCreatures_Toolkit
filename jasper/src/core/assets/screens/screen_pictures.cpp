/// @file
/// See screen_pictures.h.
#include "assets/screens/screen_pictures.h"

#include <algorithm>
#include <optional>

#include "assets/asset_list.h"
#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_graphics.h"
#include "assets/screens/screen_tiles.h"

namespace jasper::screen_pictures
{

namespace
{

/// A tile's place in a sheet.
struct Place
{
   int column;
   int row;
};

int rows_of(size_t count, int columns)
{
   return (static_cast<int>(count) + columns - 1) / columns;
}

int first_color(int bank, int bpp)
{
   return bpp == screen_tiles::kBpp8 ? 0 : bank * screen_colors::kBankSize;
}

template <typename PlaceOf>
PixelImage placed_sheet(const std::vector<Tile>& tiles, const PaletteWords& colors, int first, int columns,
                        const PlaceOf& place_of)
{
   int last_row = 0;

   for (size_t i = 0; i < tiles.size(); i++)
   {
      last_row = std::max(last_row, place_of(static_cast<int>(i)).row);
   }

   PixelImage image = PixelImage::blank(columns * Tile::kSize, (last_row + 1) * Tile::kSize);

   for (size_t i = 0; i < tiles.size(); i++)
   {
      Place place = place_of(static_cast<int>(i));
      draw_tile(image, place.column * Tile::kSize, place.row * Tile::kSize, tiles[i], {colors, first});
   }

   return image;
}

/// The sheet of a tiles asset; one of blocks shows them whole.
PixelImage own_sheet(const json::Object& asset, const CompiledTiles& tiles, const PaletteWords& colors, int bank)
{
   constexpr size_t kBlockSizes = 2;
   std::vector<Tile> shown = screen_tiles::decode(tiles);
   const json::Array* block = asset.array("block");
   const int64_t* width = asset.get("width").integer();

   if (block == nullptr || block->size() != kBlockSizes || width == nullptr)
   {
      return sheet(shown, colors, bank, tiles.bpp, columns_of(asset, tiles));
   }

   auto w = static_cast<int>(*(*block)[0].integer());
   auto h = static_cast<int>(*(*block)[1].integer());
   int across = static_cast<int>(*width) / Tile::kSize;
   int per_row = std::max(1, across / w);
   return placed_sheet(shown, colors, first_color(bank, tiles.bpp), across, [&](int i)
   {
      int number = i / (w * h);
      int tile = i % (w * h);
      return Place{number % per_row * w + tile % w, number / per_row * h + tile / w};
   });
}

} // namespace

void draw_tile(PixelImage& image, int x, int y, const Tile& tile, Ink ink, MapEntry flips)
{
   int flip_bits = (flips.is_flipped_h ? Tile::kFlipH : 0) | (flips.is_flipped_v ? Tile::kFlipV : 0);

   for (int i = 0; i < Tile::kPixels; i++)
   {
      int across = i % Tile::kSize;
      int down = i / Tile::kSize;
      int index = tile.pixel(across, down, flip_bits);
      int px = x + across;
      int py = y + down;

      if (index != 0 && px >= 0 && px < image.w && py >= 0 && py < image.h)
      {
         image.set(static_cast<size_t>(py * image.w + px), screen_colors::shown(ink.colors, ink.first_color + index));
      }
   }
}

PixelImage sheet(const std::vector<Tile>& tiles, const PaletteWords& colors, int bank, int bpp, int columns)
{
   int across = std::max(1, columns);
   return placed_sheet(tiles, colors, first_color(bank, bpp), across,
                       [&](int i) { return Place{i % across, i / across}; });
}

PixelImage map(const CompiledTilemap& map, const std::vector<Tile>& tiles, const PaletteWords& colors, int bpp,
               int first_tile)
{
   PixelImage image = PixelImage::blank(map.columns * Tile::kSize,
                                        std::max(1, rows_of(map.cells.size(), map.columns)) * Tile::kSize);

   for (size_t i = 0; i < map.cells.size(); i++)
   {
      MapEntry entry = map.is_affine ? MapEntry{map.cells[i]} : MapEntry::of(map.cells[i]);
      int tile = entry.tile - first_tile;

      if (tile >= 0 && tile < static_cast<int>(tiles.size()))
      {
         auto cell = static_cast<int>(i);
         draw_tile(image, cell % map.columns * Tile::kSize, cell / map.columns * Tile::kSize,
                   tiles[static_cast<size_t>(tile)], {colors, map.is_affine ? 0 : first_color(entry.bank, bpp)}, entry);
      }
   }

   return image;
}

PixelImage palette(const PaletteWords& colors)
{
   PixelImage image = PixelImage::blank(screen_colors::kBankSize * kSwatch,
                                        std::max(1, rows_of(colors.size(), screen_colors::kBankSize)) * kSwatch);

   for (size_t pixel = 0; pixel < image.count(); pixel++)
   {
      auto across = static_cast<size_t>(image.w);
      size_t color = pixel / across / kSwatch * screen_colors::kBankSize + pixel % across / kSwatch;

      if (color < colors.size())
      {
         image.set(pixel, Color5::from_bgr555(colors[color]).expanded());
      }
   }

   return image;
}

int columns_of(const json::Object& asset, const CompiledTiles& tiles)
{
   if (tiles.columns > 0)
   {
      return tiles.columns;
   }

   const int64_t* width = asset.get("width").integer();
   return width != nullptr && !asset.contains("block") ? std::max(1, static_cast<int>(*width) / Tile::kSize)
                                                       : kSheetColumns;
}

PixelImage preview(const Document& manifest, const std::string& key, const AssetRules& rules, const Look& look)
{
   const json::Object& asset = asset_list::get(manifest.data(), key);
   auto compiled = screen_graphics::compile(manifest, asset, rules);

   if (!compiled->palettes.empty())
   {
      return palette(compiled->palettes.front().colors);
   }

   PaletteWords colors = screen_colors::of(manifest, look.palette, rules);

   if (!compiled->tiles.empty())
   {
      return own_sheet(asset, compiled->tiles.front(), colors, look.bank);
   }

   const json::Object* source = asset_list::find(manifest.data(), look.tiles);
   std::vector<Tile> shown;
   int bpp = screen_tiles::kBpp4;

   if (source != nullptr && source->get("kind").is(screen_graphics::kTiles))
   {
      auto tiles = screen_graphics::compile(manifest, *source, rules);
      shown = screen_tiles::decode(tiles->tiles.front());
      bpp = tiles->tiles.front().bpp;
   }

   if (compiled->tilemaps.empty())
   {
      throw DocumentError("not a screen graphics asset");
   }

   return map(compiled->tilemaps.front(), shown, colors, bpp, look.first_tile);
}

} // namespace jasper::screen_pictures
