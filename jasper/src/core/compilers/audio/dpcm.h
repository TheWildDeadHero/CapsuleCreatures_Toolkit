/// @file
/// The compressed samples: blocks of 64 levels in 33 bytes, the first level whole, then a step of 4 bits per level.
#pragma once

#include <array>
#include <cstdint>
#include <vector>

#include "bytes.h"

namespace jasper::audio::dpcm
{

inline constexpr int kBlockSamples = 64;
inline constexpr int kBlockBytes = 33;

/// @name How many levels are looked at to choose a step
///@{
inline constexpr int kLookaheadMin = 1;
inline constexpr int kLookaheadMax = 8;
inline constexpr int kLookaheadDefault = 3;
///@}

/// The step of each number.
inline constexpr std::array<int, 16> kSteps = {0, 1, 4, 9, 16, 25, 36, 49, -64, -49, -36, -25, -16, -9, -4, -1};

/// A sample from -1 to 1 as a level.
int quantize(double value);

/// Compresses levels, -128 to 127.
/// @param lookahead  how many levels are looked at to choose a step
/// @param pad        whether the last block is filled with silence
Bytes encode(const std::vector<int>& levels, int lookahead = kLookaheadDefault, bool pad = true);

/// The levels of compressed bytes; throws ManifestError when there are fewer than `count`.
std::vector<int> decode(const Bytes& data, int count);

/// Bytes the player reads of a compressed sample.
int64_t bytes_read(int64_t length);

} // namespace jasper::audio::dpcm
