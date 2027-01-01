/// @file
/// A compiled tileset: its sheets as indices, its palettes, metatiles and tile animations.
#pragma once

#include <array>
#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/colors.h"
#include "compilers/images.h"
#include "ordered_map.h"
#include "worlds/map_format.h"

namespace jasper
{

/// A reference to a tile of a tileset's sheet.
struct TileRef
{
   std::string sheet;   ///< Sheet name.
   int index = 0;       ///< Tile number, row by row.
   int flips = 0;       ///< Entry bits of its flips.
};

/// One of a tileset's metatiles: tile references, or the map entries themselves in a fixed tileset.
struct Metatile
{
   std::array<std::optional<TileRef>, kMetatileTiles> tiles;   ///< Nothing: transparent.
   std::array<int, kMetatileTiles> entries{};                  ///< Used in a fixed tileset.
};

/// Tiles an animation replaces.
struct AnimationTarget
{
   std::string sheet;          ///< The sheet they are in (empty: counted from a fixed tileset's place).
   int first = 0;              ///< The first of them.
   int offset = 0;             ///< Frames the target runs ahead of the animation.
   std::optional<int> phase;   ///< Frames into the period at map entry (nothing: the compiler spreads them).
};

/// A tile animation.
struct TileAnimation
{
   std::string name;
   int count = 0;                           ///< Tiles per frame.
   int period = 0;                          ///< Screen frames per animation frame.
   int flags = 0;                           ///< How it starts, and what a map shift does to it.
   std::vector<std::vector<Tile>> frames;   ///< Its frames, each of count tiles.
   std::vector<AnimationTarget> targets;    ///< What it replaces; the first target's offset is 0.
};

/// Where a fixed tileset's tiles and palettes load.
struct FixedPlace
{
   std::string sheet;   ///< The sheet loaded there.
   int tile = 0;        ///< First VRAM tile.
   int tiles = 0;       ///< VRAM tiles owned.
   int palette = 0;     ///< First palette bank.
   int palettes = 0;    ///< Banks owned.
};

/// A tile sheet as indices, with the palette it uses.
struct Sheet
{
   std::string name;     ///< Name inside the tileset.
   std::string group;    ///< The palette group: "tileset/sheet" of the sheet owning the palette.
   IndexedImage image;   ///< The pixels.

   /// Tiles in the sheet.
   int tile_count() const;

   /// One tile.
   Tile tile(int index, const std::string& where) const;
};

/// A compiled tileset.
struct Tileset
{
   std::string name;                           ///< Name in the world.
   OrderedMap<Sheet> sheets;                   ///< Sheets by name.
   std::map<std::string, Bank> palettes;       ///< Palettes by group.
   OrderedMap<Metatile> metatiles;             ///< Metatiles by name.
   std::vector<TileAnimation> animations;
   std::optional<FixedPlace> place;            ///< Where a fixed tileset loads; nothing: packed per map.
   std::vector<Bank> bank_colors;              ///< A fixed tileset's palette banks.
   std::vector<std::filesystem::path> files;   ///< Image files the compile read.
};

} // namespace jasper
