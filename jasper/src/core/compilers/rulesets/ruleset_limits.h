/// @file
/// Numbers of the engine the rulesets are held to.
#pragma once

#include <cstdint>

namespace jasper::ruleset_limits
{

inline constexpr int64_t kU16Max = UINT16_MAX;
inline constexpr int64_t kByteMax = UINT8_MAX;

inline constexpr int kStageLimit = 15;                     ///< The lowest and highest stage a battle may have.
inline constexpr int64_t kNoStage = UINT8_MAX;             ///< Stands for "no stage".
inline constexpr int kMaxTypesPer = 3;                     ///< Most types a creature has.
inline constexpr int64_t kQ8One = 256;                     ///< x1 as a multiplier with 8 bits after the point.
inline constexpr int kQ8Shift = 8;                         ///< Bits after the point of such a multiplier.
inline constexpr int kShiftMax = 31;
inline constexpr int kPow2MaxUp = 8;                       ///< Most doublings of pow2().
inline constexpr int kPow2MaxDown = 16;                    ///< Most halvings of pow2().
inline constexpr int64_t kDrawSpan = 65536;                ///< Different values of one draw.
inline constexpr int kMaxPoints = 16;
inline constexpr int kMaxPointSources = 8;
inline constexpr int64_t kCombineValueMax = 16777215;      ///< Largest fee or value of a combination.
inline constexpr int kMaxCombineMethods = 16;
inline constexpr int kMaxCombineCount = 8;                 ///< Most creatures of a combination.
inline constexpr int kPairCount = 2;
inline constexpr int kMaxNurserySlots = 8;
inline constexpr int64_t kMaxRateScale = 4096;             ///< Largest scale of an encounter rate.
inline constexpr int64_t kMaxEncounterMethod = 15;
inline constexpr int64_t kPercentMax = 100;

} // namespace jasper::ruleset_limits
