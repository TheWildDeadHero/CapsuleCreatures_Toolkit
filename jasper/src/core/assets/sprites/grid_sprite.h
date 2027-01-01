/// @file
/// Reads direction grids: sprites with a row per pose and a column per direction.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::grid_sprite
{

/// Whether an asset is a direction grid.
bool is_grid(const json::Object& asset);

/// Whether the frames are cut from one sheet.
bool is_sheet(const json::Object& grid);

/// The columns stored: one per direction, or without the last when it mirrors the one before.
size_t columns(const json::Object& grid);

/// Whether right is left mirrored instead of stored.
bool right_mirrors_left(const json::Object& grid);

/// The names of the rows.
std::vector<std::string> rows(const json::Object& grid);

/// The animations, by rows.
std::vector<const json::Object*> animations(const json::Object& grid);

/// The number of the compiled animation an animation plays in a direction, or nothing.
std::optional<size_t> compiled_index(const json::Object& grid, size_t animation, const std::string& direction);

/// A frame as it shows.
struct Shown
{
   int frame;
   int flips;

   bool operator==(const Shown&) const = default;
};

/// What each display frame of one run through a compiled animation shows.
std::vector<Shown> timeline(const CompiledSprite& sprite, size_t index);

/// The grid's cells as frames, compiled without merging equal ones; or null, and why.
std::pair<std::shared_ptr<const CompiledSprite>, std::optional<std::string>>
cell_frames(const Document& manifest, const std::string& key);

} // namespace jasper::grid_sprite
