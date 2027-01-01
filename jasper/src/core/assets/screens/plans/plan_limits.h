/// @file
/// What the GBA's video memory holds.
#pragma once

#include <cstdint>

namespace jasper::plan_limits
{

inline constexpr int kLayers = 4;                ///< Background layers.
inline constexpr int kPriorities = 4;
inline constexpr int kCharBlocks = 4;            ///< Blocks of tiles.
inline constexpr int kScreenBlocks = 32;         ///< Blocks of maps.
inline constexpr int kMaxScreenSize = 3;         ///< The highest size of a layer's map.
inline constexpr int kEntryBytes = 2;            ///< Bytes of a map entry.
inline constexpr int kMaxMapOffset = 4096;       ///< The highest entry a map may start at.
inline constexpr int kMaxCells = 64;             ///< Most cells a window has across or down.
inline constexpr int kSpriteTiles = 1024;        ///< Tiles of the sprites' memory.
inline constexpr int kCharBlockBytes = 0x4000;   ///< Bytes of a block of tiles.
inline constexpr int kScreenBlockBytes = 0x800;  ///< Bytes of a block of maps.
inline constexpr int kBytes = kCharBlocks * kCharBlockBytes;   ///< Bytes of the backgrounds' memory.

} // namespace jasper::plan_limits
