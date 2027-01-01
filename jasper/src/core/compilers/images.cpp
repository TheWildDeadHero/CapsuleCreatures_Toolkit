/// @file
/// See images.h.
#include "compilers/images.h"

#include <functional>
#include <string_view>

namespace jasper
{

namespace
{

/// Alpha from which a pixel counts as opaque.
constexpr uint8_t kOpaqueFrom = 128;

/// A position in a tile's row or column counted from the other end: position ^ kFar.
constexpr int kFar = Tile::kSize - 1;

} // namespace

PixelImage PixelImage::blank(int w, int h)
{
   return {w, h, std::vector<uint8_t>(static_cast<size_t>(w) * static_cast<size_t>(h) * kPixelBytes)};
}

size_t PixelImage::count() const
{
   return static_cast<size_t>(w) * static_cast<size_t>(h);
}

std::optional<Color5> PixelImage::color_at(size_t pixel) const
{
   const uint8_t* at = rgba.data() + pixel * kPixelBytes;
   return at[kAlpha] < kOpaqueFrom ? std::nullopt : std::optional(Color5::from({at[0], at[kGreen], at[kBlue]}));
}

void PixelImage::set(size_t pixel, Rgb color)
{
   uint8_t* at = rgba.data() + pixel * kPixelBytes;
   at[0] = color.r;
   at[kGreen] = color.g;
   at[kBlue] = color.b;
   at[kAlpha] = kOpaque;
}

void PixelImage::key_out(Rgb key)
{
   for (size_t at = 0; at < rgba.size(); at += kPixelBytes)
   {
      if (Rgb{rgba[at], rgba[at + kGreen], rgba[at + kBlue]} == key)
      {
         rgba[at + kAlpha] = 0;
      }
   }
}

uint8_t Tile::pixel(int x, int y, int flips) const
{
   int column = (flips & kFlipH) != 0 ? x ^ kFar : x;
   int row = (flips & kFlipV) != 0 ? y ^ kFar : y;
   return pixels[static_cast<size_t>(row * kSize + column)];
}

Tile Tile::flipped(int flips) const
{
   Tile turned;

   for (int i = 0; i < kPixels; i++)
   {
      turned.pixels[static_cast<size_t>(i)] = pixel(i % kSize, i / kSize, flips);
   }

   return turned;
}

size_t TileHash::operator()(const Tile& tile) const
{
   std::string_view bytes(reinterpret_cast<const char*>(tile.pixels.data()), tile.pixels.size());
   return std::hash<std::string_view>()(bytes);
}

} // namespace jasper
