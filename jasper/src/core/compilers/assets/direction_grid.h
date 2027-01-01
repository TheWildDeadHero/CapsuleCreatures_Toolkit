/// @file
/// Compiles sprites whose frames are a grid: a column per direction and a row per pose.
#pragma once

#include <string>
#include <vector>

#include "compilers/assets/asset_input.h"
#include "compilers/assets/asset_records.h"
#include "compilers/manifests.h"
#include "json/value.h"

namespace jasper::direction_grid
{

/// The sprite layout's name.
inline constexpr const char* kLayout = "direction_grid";

/// Columns of a grid whose right frames are the left ones mirrored.
inline constexpr size_t kMirroredColumns = 3;

/// The column that right mirrors.
inline constexpr size_t kMirroredFrom = 2;

/// The directions, in the engine's order; a grid's columns are in it too.
extern const std::vector<std::string> kDirections;

/// The keys of a grid's animation.
extern const manifests::Keys kAnimationKeys;

/// A grid as a plain list of frames with an animation per direction.
struct Expanded
{
   json::Object sprite;
   size_t columns;
   std::vector<std::string> rows;   ///< The rows' names.
};

/// Turns a grid into a sprite with a list of frames.
Expanded expand(const json::Object& asset, const std::string& where);

/// Compiles a grid. Equal frames are stored once.
/// @param named  the manifest's palettes
CompiledSprite compile(const json::Object& asset, const json::Object& named, AssetInput& input,
                       const std::string& where);

} // namespace jasper::direction_grid
