/// @file
/// Pictures of the graphics a screen loads.
#pragma once

#include <string>
#include <vector>

#include "assets/asset_checks.h"
#include "assets/screens/map_entry.h"
#include "compilers/assets/asset_records.h"
#include "compilers/images.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::screen_pictures
{

/// Pixels of a color's square.
inline constexpr int kSwatch = 12;

/// Tiles per row of a sheet that doesn't say.
inline constexpr int kSheetColumns = 16;

/// How a palette is used for a tile.
struct Ink
{
   const PaletteWords& colors;
   int first_color = 0;   ///< The palette's entry that index 0 stands for.
};

/// What a graphics asset is shown with.
struct Look
{
   std::string palette = {};   ///< The palette's key; empty: grays.
   int bank = 0;               ///< The palette's bank, for tiles.
   std::string tiles = {};     ///< The key of the tiles, for a map.
   int first_tile = 0;         ///< The number the first tile has in the map.
};

/// Draws a tile; index 0 stays see-through.
void draw_tile(PixelImage& image, int x, int y, const Tile& tile, Ink ink, MapEntry flips = {});

/// A sheet of tiles in reading order.
PixelImage sheet(const std::vector<Tile>& tiles, const PaletteWords& colors, int bank, int bpp,
                 int columns = kSheetColumns);

/// A map drawn with tiles.
/// @param bpp         the tiles' bits per pixel
/// @param first_tile  the number the first tile has in the map
PixelImage map(const CompiledTilemap& map, const std::vector<Tile>& tiles, const PaletteWords& colors, int bpp,
               int first_tile = 0);

/// A palette as squares, a bank per row.
PixelImage palette(const PaletteWords& colors);

/// The tiles per row an asset's sheet is shown with.
int columns_of(const json::Object& asset, const CompiledTiles& tiles);

/// An asset as a game would show it; throws DocumentError when it does not compile.
PixelImage preview(const Document& manifest, const std::string& key, const AssetRules& rules, const Look& look = {});

} // namespace jasper::screen_pictures
