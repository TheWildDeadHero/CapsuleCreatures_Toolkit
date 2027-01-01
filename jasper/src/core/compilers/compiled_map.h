/// @file
/// A map compiled against its tilesets: what the engine loads, before it is written as C++.
#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <unordered_map>
#include <vector>

#include "compilers/colors.h"
#include "compilers/images.h"
#include "compilers/tileset.h"
#include "worlds/map_format.h"

namespace jasper
{

/// Metatile id of a cell that shows nothing on a layer.
inline constexpr uint16_t kNoMetatile = 0xFFFF;

/// Attribute cell of an unpainted cell.
inline constexpr uint32_t kUnpainted = 0xFFFFFFFF;

/// Map entry bits of the tile number.
inline constexpr int kEntryTileMask = 0x3FF;

/// Position of the palette bank in a map entry.
inline constexpr int kEntryBankShift = 12;

/// A chunk of a compiled map.
struct CompiledChunk
{
   Cell at;                                      ///< Its position, in chunks.
   std::vector<uint32_t> cells;                  ///< Its attribute cells with the world's behavior numbers.
   std::vector<std::vector<uint16_t>> layers;    ///< Per tile layer, its metatile ids.
};

/// A tile animation as a map loads it.
struct MapAnimation
{
   std::string name;          ///< "tileset/name".
   TileAnimation source;      ///< The tileset's animation.
   std::vector<int> first;    ///< The first VRAM tile of each of its targets.
};

/// A cell change of an override set.
struct OverrideCell
{
   Cell cell;
   int layer = 0;
   std::optional<std::array<int, kMetatileTiles>> entries;   ///< Map entries; nothing when it shows a metatile.
   int metatile = 0;                                         ///< The metatile id shown (kNoMetatile: nothing).
};

/// Cells a script can switch to another look.
struct OverrideSet
{
   std::string name;
   std::string persist;                       ///< Where its state is kept: "map", "flag" or "var".
   std::optional<std::string> persist_name;   ///< The flag's or variable's name.
   int value = 0;                             ///< The variable's value.
   std::vector<OverrideCell> cells;           ///< What it changes.
};

/// A tile layer as a map loads it.
struct CompiledLayer
{
   int bg;
   int priority;
};

/// A compiled map.
struct CompiledMap
{
   /// Sides of the object view: left, right, up, down.
   static constexpr size_t kViewSides = 4;

   /// The most cells it reaches on a side.
   static constexpr int kMaxViewCells = 127;

   std::string name;
   uint32_t key = 0;                                        ///< The map's asset key.
   std::vector<CompiledLayer> layers;
   std::vector<std::string> dictionary;                     ///< The resolved metatile dictionary.
   std::vector<std::array<int, kMetatileTiles>> metatiles;  ///< Map entries: tile, flips and palette bank.
   std::vector<Tile> tiles;                                 ///< The tiles loaded into VRAM.
   std::vector<Bank> palettes;                              ///< The palette banks loaded.
   std::vector<MapAnimation> animations;                    ///< The tile animations running.
   std::vector<CompiledChunk> chunks;                       ///< By row, then column.
   CellArea grid;                                           ///< The rectangle of chunk positions the map spans.
   CellArea border_area;                                    ///< The border's phase and size.
   std::vector<std::vector<uint16_t>> border;               ///< Per tile layer, the border's metatile ids.
   Color5 backdrop;                                         ///< The color behind every layer.
   int flags = 0;                                           ///< Running off, escape point.
   int darkness = 0;                                        ///< The darkness level (0: lit).
   int tags = 0;                                            ///< A bit per map tag of the world.
   std::array<int, kViewSides> object_view{};               ///< Cells around the walker objects spawn in.
   std::vector<OverrideSet> override_sets;

   /// Chunks by position, for metatile_at().
   std::unordered_map<Cell, size_t, CellHash> chunk_index;

   /// The metatile id a layer shows at a cell, the border included.
   uint16_t metatile_at(size_t layer, Cell cell) const;
};

} // namespace jasper
