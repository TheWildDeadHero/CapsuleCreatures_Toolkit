/// @file
/// See tile_packing.h.
#include "compilers/assets/tile_packing.h"

#include <algorithm>

namespace jasper::tile_packing
{

namespace
{

constexpr size_t kBits4bpp = 4;
constexpr size_t kBits8bpp = 8;
constexpr size_t kSide = Tile::kSize;
constexpr uint32_t kPixelMask = 0xF;

} // namespace

Tile cut(const IndexedImage& image, int column, int row)
{
   Tile tile;

   for (int y = 0; y < Tile::kSize; y++)
   {
      auto from = image.indices.begin() + (row * Tile::kSize + y) * image.w + column * Tile::kSize;
      std::copy_n(from, Tile::kSize, tile.pixels.begin() + y * Tile::kSize);
   }

   return tile;
}

std::vector<Tile> cut_all(const IndexedImage& image)
{
   std::vector<Tile> tiles;

   for (int row = 0; row < image.h / Tile::kSize; row++)
   {
      for (int column = 0; column < image.w / Tile::kSize; column++)
      {
         tiles.push_back(cut(image, column, row));
      }
   }

   return tiles;
}

TileWords pack(const std::vector<Tile>& tiles, bool is_8bpp)
{
   size_t bits = is_8bpp ? kBits8bpp : kBits4bpp;
   size_t per_word = kWordBytes * kBits8bpp / bits;
   TileWords words;
   words.reserve(tiles.size() * Tile::kPixels / per_word);

   for (const Tile& tile : tiles)
   {
      for (size_t start = 0; start < tile.pixels.size(); start += per_word)
      {
         uint32_t word = 0;

         for (size_t i = 0; i < per_word; i++)
         {
            word |= static_cast<uint32_t>(tile.pixels[start + i]) << (bits * i);
         }

         words.push_back(word);
      }
   }

   return words;
}

std::vector<uint8_t> unpack(const uint32_t* words, size_t count)
{
   std::vector<uint8_t> pixels(count * kSide);

   for (size_t i = 0; i < pixels.size(); i++)
   {
      pixels[i] = static_cast<uint8_t>(words[i / kSide] >> (kBits4bpp * (i % kSide)) & kPixelMask);
   }

   return pixels;
}

} // namespace jasper::tile_packing
