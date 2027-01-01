/// @file
/// Compiles sprite assets given as a list of frames (see direction_grid.h for the other layout).
#pragma once

#include <array>
#include <string>

#include "compilers/assets/asset_input.h"
#include "compilers/assets/asset_records.h"
#include "compilers/manifests.h"
#include "json/value.h"

namespace jasper::sprites
{

/// Highest mirroring of a frame: 1 horizontal, 2 vertical, 3 both.
inline constexpr int kMaxFlip = 3;

/// Entries of the walk animations' step table.
inline constexpr size_t kStepEntries = 4;

/// Most frames an animation shows.
inline constexpr int kMaxAnimationFrames = 255;

/// Longest time a frame shows, in display frames.
inline constexpr int kMaxDuration = 255;

/// Display frames a frame shows when the animation doesn't say.
inline constexpr int kDefaultPeriod = 8;

/// The palette made from the frames' colors.
inline constexpr const char* kAutoPalette = "auto";

/// An object size the GBA has, with its numbers.
struct ObjectSize
{
   int w;
   int h;
   int shape;
   int size;
};

/// @name The numbers of the object shapes
///@{
inline constexpr int kSquare = 0;
inline constexpr int kWide = 1;
inline constexpr int kTall = 2;
///@}

inline constexpr std::array<ObjectSize, 12> kObjectSizes = {{
   {8, 8, kSquare, 0}, {16, 16, kSquare, 1}, {32, 32, kSquare, 2}, {64, 64, kSquare, 3},
   {16, 8, kWide, 0}, {32, 8, kWide, 1}, {32, 16, kWide, 2}, {64, 32, kWide, 3},
   {8, 16, kTall, 0}, {8, 32, kTall, 1}, {16, 32, kTall, 2}, {32, 64, kTall, 3},
}};

/// An object size by its pixels, or null.
const ObjectSize* object_size(const json::Value& w, const json::Value& h);

/// The keys of a sprite, of either layout.
extern const manifests::Keys kKeys;

/// Compiles a sprite.
/// @param asset  the asset, without editor data
/// @param named  the manifest's palettes
CompiledSprite compile(const json::Object& asset, const json::Object& named, AssetInput& input,
                       const std::string& where);

} // namespace jasper::sprites
