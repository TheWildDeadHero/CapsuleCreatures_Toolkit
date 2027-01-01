/// @file
/// Numbers and words of the map and tileset formats, as the engine's map compiler defines them, and the cells of maps.
#pragma once

#include <array>
#include <cstddef>
#include <cstdint>
#include <functional>
#include <string>
#include <string_view>
#include <vector>

#include "numbers.h"

namespace jasper
{

/// @name Schemas
///@{
inline constexpr std::string_view kProjectSchema = "capsule.project/1";
inline constexpr std::string_view kWorldSchema = "capsule.world/1";
inline constexpr std::string_view kTilesetSchema = "capsule.tileset/2";
inline constexpr std::string_view kMapSchema = "capsule.map/2";
///@}

/// @name Chunks
///@{
inline constexpr int kChunkShift = 3;                       ///< Shift from a metatile coordinate to its chunk's.
inline constexpr int kChunk = 1 << kChunkShift;             ///< Metatiles per chunk side.
inline constexpr int kChunkMask = kChunk - 1;               ///< Mask of a coordinate's position inside its chunk.
inline constexpr int kChunkCells = kChunk * kChunk;         ///< Cells of a chunk.
///@}

/// @name Limits
///@{
inline constexpr int kMaxLayers = 4;              ///< Tile layers a map may have, one per GBA background.
inline constexpr int kMaxBg = kMaxLayers - 1;     ///< The highest background number.
inline constexpr int kMaxPriority = 3;            ///< The backmost draw priority; 0 is the front.
inline constexpr int kMaxMetatiles = 0xFFF;       ///< Entries a map's metatile dictionary may hold.
inline constexpr int kMaxTiles = 1024;            ///< 4bpp tiles a map's VRAM holds.
inline constexpr int kMaxPalettes = 13;           ///< Background palette banks a map may use.
inline constexpr int kMaxAnimations = 32;         ///< Tile animations a map may run.
inline constexpr int kMaxBehaviors = 256;         ///< Entries a map's behavior dictionary may hold.
inline constexpr int kMaxBorderSize = 8;          ///< Largest border side, in metatiles.
inline constexpr int kMaxMapTags = 16;            ///< Map tags a world may declare.
inline constexpr int kMaxDarkness = 15;           ///< Darkness levels a world may declare.
inline constexpr int kDefaultDarknessLevels = 4;  ///< Darkness levels of a world that states none.
inline constexpr int kMetatileTiles = 4;          ///< Tile references of a metatile (2 x 2 tiles).
///@}

/// @name Words
///@{
inline constexpr std::string_view kAllMetatiles = "all";          ///< A dictionary of every metatile of the tilesets.
inline constexpr std::string_view kDefaultBehavior = "normal";    ///< The behavior of a world that names none.
inline constexpr std::string_view kDefaultBackdrop = "#000000";   ///< The backdrop color of a map that names none.
inline constexpr std::string_view kDefaultPurpose = "terrain";    ///< The purpose of a layer that names none.
inline constexpr std::string_view kLayerContent = "tilemap";      ///< The content of every tile layer.
///@}

/// Layer purposes, in the order editors offer them.
inline constexpr std::array<std::string_view, 7> kPurposes = {
   "terrain", "geometry", "canopy", "infrastructure", "backdrop", "environment_effect", "unused",
};

/// A tile layer of a new map.
struct LayerSpec
{
   int bg;                     ///< The background it is drawn on.
   int priority;               ///< Its draw priority (0 is the front).
   std::string_view purpose;   ///< One of kPurposes.
};

/// Tile layers of a new map, back to front. BG0 stays free for text windows.
inline constexpr std::array<LayerSpec, 3> kDefaultLayers = {{{3, 3, "terrain"}, {2, 2, "terrain"}, {1, 1, "canopy"}}};

/// A cell of a map, in metatiles.
struct Cell
{
   int x = 0;   ///< Column.
   int y = 0;   ///< Row.

   bool operator==(const Cell&) const = default;
};

/// Lets cells be keys of hash tables.
struct CellHash
{
   size_t operator()(const Cell& cell) const
   {
      constexpr int kHalf = 32;
      uint64_t both = static_cast<uint64_t>(static_cast<uint32_t>(cell.x)) << kHalf | static_cast<uint32_t>(cell.y);
      return std::hash<uint64_t>()(both);
   }
};

/// The position of the chunk holding a cell.
constexpr Cell chunk_of(Cell cell)
{
   return {cell.x >> kChunkShift, cell.y >> kChunkShift};
}

/// Where a cell is in a chunk's cells, rows first.
constexpr size_t index_in_chunk(Cell cell)
{
   return static_cast<size_t>((cell.y & kChunkMask) * kChunk + (cell.x & kChunkMask));
}

/// A position wrapped into 0 to size - 1, also when it is negative.
constexpr int wrap(int position, int size)
{
   return (position % size + size) % size;
}

/// A rectangle of a map, in metatiles.
struct CellArea
{
   int x = 0;   ///< Left column.
   int y = 0;   ///< Top row.
   int w = 0;   ///< Columns.
   int h = 0;   ///< Rows.

   bool operator==(const CellArea&) const = default;

   /// The smallest area holding two cells.
   static CellArea between(Cell a, Cell b);

   /// The cells, rows first.
   std::vector<Cell> cells() const;

   /// Whether a cell is inside.
   bool contains(Cell cell) const;
};

/// A field of an attribute cell.
enum class AttributeField
{
   Collision,   ///< 0 passable, 1-3 blocked.
   Elevation,   ///< The level, 0-15.
   Behavior,    ///< Index into the map's behavior dictionary.
   Encounter,   ///< Whether wild encounters happen here.
   Slot,        ///< Which of the map's encounter tables the cell uses.
   Env,         ///< Environment tag, 0-255.
};

/// Every field, in the order editors list them.
inline constexpr std::array<AttributeField, 6> kAttributeFields = {
   AttributeField::Collision, AttributeField::Elevation, AttributeField::Behavior,
   AttributeField::Encounter, AttributeField::Slot, AttributeField::Env,
};

/// Attribute cells: one 32-bit number per painted cell.
namespace attribute_cell
{

/// Every bit a field uses.
inline constexpr int64_t kCellBits = 0x07FFFFFF;

/// A newly painted cell: the first behavior, everything else 0.
inline constexpr int64_t kDefault = 0;

/// The highest value of a field.
int64_t highest(AttributeField field);

/// The name the manifests' tools give a field.
std::string_view name(AttributeField field);

/// A field's value.
int64_t get(int64_t cell, AttributeField field);

/// The cell with one field changed.
int64_t with(int64_t cell, AttributeField field, int64_t value);

} // namespace attribute_cell

} // namespace jasper
