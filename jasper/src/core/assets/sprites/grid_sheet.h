/// @file
/// The sheet of a direction grid as rows of blocks, one frame's palette indices each. Edits write a new sheet beside
/// the old one, so undo finds the old file.
#pragma once

#include <cstdint>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper::grid_sheet
{

using Block = std::vector<uint8_t>;
using Blocks = std::vector<std::vector<Block>>;

/// The blocks of a grid's sheet, by row and column.
Blocks read(const Document& manifest, const json::Object& grid);

/// Writes blocks as a new sheet with the old one's palette, and names it in the grid.
void write(const Document& manifest, json::Object& grid, const Blocks& blocks);

/// A block mirrored left to right.
/// @param w  pixels per row
Block mirrored(Block block, int w);

} // namespace jasper::grid_sheet
