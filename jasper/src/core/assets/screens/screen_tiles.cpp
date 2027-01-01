/// @file
/// See screen_tiles.h.
#include "assets/screens/screen_tiles.h"

#include <algorithm>
#include <climits>

#include "compilers/assets/screen_asset_compiler.h"
#include "compilers/assets/tile_packing.h"

namespace jasper::screen_tiles
{

int tile_bytes(int bpp)
{
   return static_cast<int>(bpp == kBpp8 ? screen_assets::kTileBytes8bpp : screen_assets::kTileBytes4bpp);
}

std::vector<uint8_t> bytes_of(const TileWords& words)
{
   std::vector<uint8_t> bytes;
   bytes.reserve(words.size() * tile_packing::kWordBytes);

   for (uint32_t word : words)
   {
      for (size_t i = 0; i < tile_packing::kWordBytes; i++)
      {
         bytes.push_back(static_cast<uint8_t>(word >> (i * CHAR_BIT)));
      }
   }

   return bytes;
}

std::vector<Tile> decode(const CompiledTiles& tiles)
{
   std::vector<uint8_t> bytes = bytes_of(tiles.words);
   auto size = static_cast<size_t>(tile_bytes(tiles.bpp));
   std::vector<Tile> found;

   for (size_t at = 0; at + size <= bytes.size(); at += size)
   {
      found.push_back(decode(std::span(bytes).subspan(at, size), tiles.bpp));
   }

   return found;
}

Tile decode(std::span<const uint8_t> bytes, int bpp)
{
   constexpr size_t kPixelsPerByte = 2;
   constexpr int kNibbleMask = 0xF;
   Tile tile;

   if (bpp == kBpp8)
   {
      std::ranges::copy(bytes, tile.pixels.begin());
      return tile;
   }

   for (size_t i = 0; i < tile.pixels.size(); i++)
   {
      tile.pixels.at(i) = static_cast<uint8_t>(
         bytes[i / kPixelsPerByte] >> (kBpp4 * static_cast<int>(i % kPixelsPerByte)) & kNibbleMask);
   }

   return tile;
}

} // namespace jasper::screen_tiles
