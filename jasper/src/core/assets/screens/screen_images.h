/// @file
/// Palette PNG files that become tiles, maps and palettes, and tiles that become one.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "assets/asset_checks.h"
#include "assets/screens/screen_tiles.h"
#include "compilers/images.h"
#include "documents/document.h"

namespace jasper::screen_images
{

/// Tiles and the map that shows their picture again.
struct CutImage
{
   std::vector<Tile> tiles;
   std::vector<int> entries;
};

/// Cuts a picture into tiles and the map that shows it again; throws DocumentError when it does not cut into tiles.
/// @param bpp         bits per pixel of the tiles
/// @param is_sharing  whether tiles that look the same, also mirrored, are stored once
CutImage cut(const IndexedImage& image, int bpp = screen_tiles::kBpp4, bool is_sharing = true);

/// A picture's entries in the order a layer's map stores them: whole screens of 32 cells a row. Throws DocumentError
/// when the picture is wider than a layer.
std::vector<int> screen_order(const std::vector<int>& entries, int columns, int rows);

/// Makes tiles (a file beside the manifest), a map and a palette of a palette PNG.
/// @param name       the assets' name
/// @param is_screen  whether it is a background; otherwise its tiles stay in reading order without a map
/// @param bpp        bits per pixel of the tiles
/// @return the keys added
std::vector<std::string> import(Document& manifest, const AssetRules& rules, const std::string& name,
                                const std::filesystem::path& path, bool is_screen = true,
                                int bpp = screen_tiles::kBpp4);

/// Writes tiles as a palette PNG in a palette.
/// @param palette_key  the palette; empty: grays
void export_tiles(const Document& manifest, const AssetRules& rules, const std::string& key,
                  const std::filesystem::path& path, const std::string& palette_key = {}, int bank = 0);

} // namespace jasper::screen_images
