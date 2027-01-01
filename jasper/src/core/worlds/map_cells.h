/// @file
/// The cells of a map: sparse chunks of 8 x 8 metatiles. Each chunk holds an attribute cell per metatile (null:
/// unpainted, the border shows there) and one grid of dictionary indices per tile layer.
///
/// Functions that change a map belong inside its document's edit().
#pragma once

#include <functional>
#include <optional>
#include <unordered_map>
#include <vector>

#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper::map_cells
{

/// Most cells one flood fill changes.
inline constexpr int kFillLimit = 65536;

/// The dictionary index painted at a cell, or nothing to leave the cell alone.
using Pattern = std::function<std::optional<int>(Cell)>;

/// Chunks by position.
using ChunkIndex = std::unordered_map<Cell, const json::Object*, CellHash>;

/// @name Chunks
///@{

/// A map's chunks.
std::vector<const json::Object*> chunks(const json::Object& map);

/// A chunk's position, in chunks.
Cell position(const json::Object& chunk);

/// Chunks by position, for views that read many cells. Good until the map changes.
ChunkIndex chunk_index(const json::Object& map);

/// The metatiles covered by every chunk, or nothing without chunks.
std::optional<CellArea> bounds(const json::Object& map);

/// Removes the chunks without a painted cell.
void trim(json::Object& map);

/// A grid of a chunk without anything on it.
json::Array empty_grid();

/// A chunk's grid for a tile layer, created when it is missing or null.
json::Array& grid(json::Object& chunk, int layer, int layer_count);
///@}

/// @name Reading cells
///@{

/// A dictionary index from its JSON value.
std::optional<int> index(const json::Value& value);

/// A dictionary index as a JSON value.
json::Value value(std::optional<int> index);

/// A chunk's attribute cell, or nothing when it is unpainted (or there is no chunk).
std::optional<int64_t> attribute_in(const json::Object* chunk, Cell cell);

/// The dictionary index a chunk shows on a layer, or nothing.
std::optional<int> tile_in(const json::Object* chunk, int layer, Cell cell);

/// An attribute cell, or nothing when it is unpainted.
std::optional<int64_t> get_attribute(const json::Object& map, Cell cell);

/// The dictionary index painted on a layer, or nothing.
std::optional<int> get_tile(const json::Object& map, int layer, Cell cell);

/// Whether a cell is painted (elsewhere the border shows, and it is always blocked).
bool is_painted(const json::Object& map, Cell cell);
///@}

/// @name Painting
///@{

/// Paints a dictionary index on a layer, or clears the layer there (nothing). A tile on an unpainted cell paints the
/// cell with default attributes; painting outside every chunk adds one.
void paint(json::Object& map, int layer, Cell cell, std::optional<int> tile);

/// Paints cells from a pattern.
void paint_all(json::Object& map, int layer, const std::vector<Cell>& cells, const Pattern& pattern);

/// Unpaints a cell: its attributes and every layer's tile go, so the border shows.
void erase(json::Object& map, Cell cell);

/// Changes one attribute of a painted cell; unpainted cells stay as they are.
void set_attribute(json::Object& map, Cell cell, AttributeField field, int64_t new_value);

/// Fills the area of cells that show the same thing on a layer as the start does, inside existing chunks. Painted and
/// unpainted cells are kept apart.
/// @param single  whether the pattern is one metatile everywhere
void fill(json::Object& map, int layer, Cell start, const Pattern& pattern, bool single);

/// Fills one attribute over the painted cells around the start that have the same value of it.
void fill_attribute(json::Object& map, Cell start, AttributeField field, int64_t new_value);
///@}

} // namespace jasper::map_cells
