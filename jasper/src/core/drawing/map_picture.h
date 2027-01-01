/// @file
/// Draws compiled maps the way the engine shows them.
#pragma once

#include <array>
#include <optional>
#include <vector>

#include "compilers/compiled_map.h"
#include "compilers/images.h"
#include "worlds/map_format.h"

namespace jasper::map_picture
{

/// Pixels per side of a metatile.
inline constexpr int kMetatile = Tile::kSize + Tile::kSize;

using Entries = std::array<int, kMetatileTiles>;

/// What map entries refer to. Both must outlive this.
struct Colors
{
   const std::vector<Tile>& tiles;
   const std::vector<Bank>& palettes;
};

/// Other entries for a cell of a layer.
struct ShownCell
{
   Cell cell;
   size_t layer;
   std::optional<Entries> entries;   ///< Nothing: the layer shows nothing there.
};

/// What a picture shows instead of the map's own.
struct Changes
{
   std::vector<ShownCell> cells = {};
   const std::vector<Tile>* tiles = nullptr;   ///< The tiles loaded, or null for the map's.
};

/// Draws a rectangle of a map, border included.
/// @param map      the compiled map
/// @param area     the cells to draw
/// @param changes  what shows otherwise
PixelImage render(const CompiledMap& map, const CellArea& area, const Changes& changes = {});

/// A compiled map's layers back to front: higher priority numbers behind, on a tie the higher background behind.
std::vector<size_t> back_to_front(const CompiledMap& map);

/// Draws a metatile's four tiles, leaving pixels it does not cover as they are.
void draw_metatile(PixelImage& image, int left, int top, const Colors& colors, const Entries& entries);

} // namespace jasper::map_picture
