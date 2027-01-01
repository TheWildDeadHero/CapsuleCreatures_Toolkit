/// @file
/// Cuts pictures into tiles and packs them as the GBA reads them.
#pragma once

#include <vector>

#include "compilers/assets/asset_records.h"
#include "compilers/images.h"

namespace jasper::tile_packing
{

/// 32-bit words of a tile with 4 bits per pixel.
inline constexpr size_t kWords4bpp = 8;

inline constexpr size_t kWordBytes = 4;

/// One tile of a picture.
Tile cut(const IndexedImage& image, int column, int row);

/// Every tile of a picture, in reading order.
std::vector<Tile> cut_all(const IndexedImage& image);

/// Tiles as 32-bit words, the leftmost pixel in the lowest bits.
/// @param is_8bpp  whether a pixel has 8 bits instead of 4
TileWords pack(const std::vector<Tile>& tiles, bool is_8bpp = false);

/// The pixels of tiles with 4 bits each, one byte per pixel.
std::vector<uint8_t> unpack(const uint32_t* words, size_t count);

} // namespace jasper::tile_packing
