/// @file
/// Images in memory: true color, palette indices, and 8 x 8 tiles.
#pragma once

#include <array>
#include <cstddef>
#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/colors.h"

namespace jasper
{

/// An image of 8-bit RGBA pixels.
struct PixelImage
{
   /// Bytes per pixel, and where each channel is in one.
   static constexpr size_t kPixelBytes = 4;
   static constexpr size_t kGreen = 1;
   static constexpr size_t kBlue = 2;
   static constexpr size_t kAlpha = 3;

   /// Alpha of a pixel that hides what is behind it.
   static constexpr uint8_t kOpaque = 255;

   int w = 0;
   int h = 0;
   std::vector<uint8_t> rgba;   ///< Four bytes per pixel, rows first.

   /// A see-through image.
   static PixelImage blank(int w, int h);

   /// Pixels.
   size_t count() const;

   /// A pixel's 5-bit color, or nothing when it is transparent.
   std::optional<Color5> color_at(size_t pixel) const;

   /// Sets a pixel to an opaque color.
   void set(size_t pixel, Rgb color);

   /// Makes every pixel of one color transparent.
   void key_out(Rgb key);
};

/// Imported images no file holds yet, by the paths the manifest gives them.
using PendingImages = std::map<std::string, PixelImage>;

/// An image of palette indices (0 is transparent).
struct IndexedImage
{
   int w = 0;
   int h = 0;
   std::vector<uint8_t> indices;   ///< One byte per pixel, rows first.
};

/// One 8 x 8 tile of palette indices.
struct Tile
{
   static constexpr int kSize = 8;                   ///< Pixels per side.
   static constexpr int kPixels = kSize * kSize;     ///< Pixels of a tile.
   static constexpr int kFlipH = 0x400;              ///< Map entry bit: drawn flipped left to right.
   static constexpr int kFlipV = 0x800;              ///< Map entry bit: drawn flipped top to bottom.

   /// The flips a tile can be drawn with, as map entry bits.
   static constexpr std::array<int, 4> kOrientations = {0, kFlipH, kFlipV, kFlipH | kFlipV};

   std::array<uint8_t, kPixels> pixels{};   ///< Rows first. All 0: the empty tile.

   bool operator==(const Tile&) const = default;

   /// The palette index a pixel shows when the tile is drawn with some flip bits.
   uint8_t pixel(int x, int y, int flips) const;

   /// The tile as it looks drawn with some flip bits.
   Tile flipped(int flips) const;
};

/// Lets tiles be keys of hash tables.
struct TileHash
{
   size_t operator()(const Tile& tile) const;
};

} // namespace jasper
