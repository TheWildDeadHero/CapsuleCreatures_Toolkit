/// @file
/// Tiles a screen loads, as bytes and as pixels.
#pragma once

#include <cstdint>
#include <span>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "compilers/images.h"

namespace jasper::screen_tiles
{

inline constexpr int kBpp4 = 4;   ///< Bits per pixel of tiles that use one bank.
inline constexpr int kBpp8 = 8;   ///< Bits per pixel of tiles that use the whole palette.

/// Bytes of a tile.
int tile_bytes(int bpp);

/// The bytes of compiled tiles.
std::vector<uint8_t> bytes_of(const TileWords& words);

/// The tiles of compiled ones.
std::vector<Tile> decode(const CompiledTiles& tiles);

/// The indices of one tile's bytes.
Tile decode(std::span<const uint8_t> bytes, int bpp);

} // namespace jasper::screen_tiles
