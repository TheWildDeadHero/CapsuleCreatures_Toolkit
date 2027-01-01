/// @file
/// Small numbers that several files need, by name.
#pragma once

#include <array>
#include <cstddef>

namespace jasper
{

/// Two parts of something: what halves and doubles a number.
inline constexpr int kHalves = 2;

/// Things in a pair.
inline constexpr size_t kPairSize = 2;

/// What the second thing of a name gets after it: NAME, NAME2, NAME3.
inline constexpr int kSecondNumber = 2;

template <typename T>
using PairOf = std::array<T, kPairSize>;

} // namespace jasper
