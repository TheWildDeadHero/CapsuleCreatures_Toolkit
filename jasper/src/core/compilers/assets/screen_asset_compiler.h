/// @file
/// Compiles what a full screen loads: tiles, maps and colors.
#pragma once

#include <string>

#include "compilers/assets/asset_input.h"
#include "compilers/assets/asset_records.h"
#include "compilers/manifests.h"
#include "json/value.h"

namespace jasper::screen_assets
{

/// @name Bytes of a tile
///@{
inline constexpr size_t kTileBytes4bpp = 32;
inline constexpr size_t kTileBytes8bpp = 64;
///@}

/// Entries per row of a map that doesn't say.
inline constexpr int kDefaultColumns = 32;

/// Most entries per row.
inline constexpr int kMaxColumns = 255;

/// @name The keys of each kind
///@{
extern const manifests::Keys kTilesKeys;
extern const manifests::Keys kTilemapKeys;
extern const manifests::Keys kPaletteKeys;
///@}

/// Compiles a block of tiles.
CompiledTiles compile_tiles(const json::Object& asset, AssetInput& input, const std::string& where);

/// Compiles a map.
CompiledTilemap compile_tilemap(const json::Object& asset, AssetInput& input, const std::string& where);

/// Compiles a palette, whose colors are "#rrggbb" or numbers.
CompiledPalette compile_palette(const json::Object& asset, const std::string& where);

} // namespace jasper::screen_assets
