/// @file
/// Limits, words and keys of tileset manifests, for the compiler and for the editor that keeps to them.
#pragma once

#include <array>
#include <cstddef>
#include <string_view>

#include "compilers/manifests.h"

namespace jasper::tileset_compiler
{

/// @name Animations
///@{
inline constexpr int kMaxAnimationTiles = 32;       ///< Tiles of a frame.
inline constexpr int kMaxAnimationTargets = 64;     ///< Targets besides the first one, of an animation and of a map.
inline constexpr int kMinAnimationFrames = 2;
inline constexpr int kMaxAnimationFrames = 255;
inline constexpr int kDefaultAnimationPeriod = 16;  ///< Screen frames per frame when the manifest states none.
inline constexpr int kMaxAnimationPeriod = 255;
///@}

/// @name Animation flags
///@{
inline constexpr int kFromSheet = 1;        ///< No frame is loaded at map entry.
inline constexpr int kReloadOnShift = 2;    ///< A map shift loads the map's own tiles again.
inline constexpr int kRestartOnShift = 4;   ///< A map shift starts it over.
///@}

/// What a map shift does to an animation.
struct ShiftRule
{
   std::string_view word;   ///< The manifest's word.
   int flags;
};

inline constexpr std::array<ShiftRule, 3> kOnShift = {{
   {"keep", 0}, {"reload", kReloadOnShift}, {"restart", kReloadOnShift | kRestartOnShift},
}};

/// @name Palettes and entries
///@{
inline constexpr size_t kBankColors = 16;      ///< Colors of a palette bank.
inline constexpr int kMaxPixel4bpp = 15;       ///< The highest palette index of a 4bpp pixel.
inline constexpr int kMaxEntry = 0xFFFF;       ///< The highest map entry.
///@}

/// @name Keys of animations and their targets
///@{
inline const manifests::Keys kAnimationKeys = {"name",  "tiles",      "count",    "frames", "period",
                                               "phase", "from_sheet", "on_shift", "targets"};
inline const manifests::Keys kFixedAnimationKeys = {"name",  "at",         "count",    "frames", "period",
                                                    "phase", "from_sheet", "on_shift", "targets"};
inline const manifests::Keys kTargetKeys = {"tiles", "offset", "phase"};
inline const manifests::Keys kFixedTargetKeys = {"at", "offset", "phase"};
///@}

} // namespace jasper::tileset_compiler
