/// @file
/// The sizes of the engine's effect machine.
#pragma once

#include <cstdint>

namespace jasper::effects
{

/// @name What one run may use
///@{
inline constexpr int kStack = 16;
inline constexpr int kLocals = 8;
inline constexpr int kCallDepth = 4;
inline constexpr int kHookDepth = 4;
inline constexpr int kHookEvents = 32;
inline constexpr int kStepEvents = 128;
inline constexpr int kMaxRepeat = 16;
inline constexpr int kMaxActionArguments = 3;
inline constexpr int kMaxProgramBytes = 0xFFFF;
///@}

/// @name What a battle holds
///@{
inline constexpr int kMaxBattlers = 24;
inline constexpr int kMaxPositions = 6;
inline constexpr int kMaxSides = 4;
inline constexpr int kMaxParties = 6;
inline constexpr int kMaxCounters = 8;
inline constexpr int kMaxWords = 4;
inline constexpr int kMaxTags = 16;
inline constexpr int kMaxCombineInputs = 8;
inline constexpr int kMaxInheritPick = 32;
inline constexpr int kMaxStageId = 63;
///@}

/// @name Numbers
///@{
inline constexpr int kNoText = 0xFFFF;
inline constexpr int kMaxId8 = 0xFF;
inline constexpr int kMaxId16 = 0xFFFE;
inline constexpr int kMaxWord = 0xFFFF;
inline constexpr int kMaxNibble = 15;
inline constexpr int kByteMask = 0xFF;
inline constexpr int kFactorOne = 256;   ///< A factor of 1, with 8 bits after the point.
inline constexpr int kFactorShift = 8;
inline constexpr int kMaxShift = 31;
///@}

/// Who or what an instruction is about.
namespace subjects
{
inline constexpr int kHolder = 0;
inline constexpr int kOther = 1;
inline constexpr int kUser = 2;
inline constexpr int kTarget = 3;
inline constexpr int kMove = 4;
inline constexpr int kField = 5;
inline constexpr int kNone = 6;
inline constexpr int kLocal = 0x10;      ///< The first local that holds a battler.
inline constexpr int kInput = 0x21;      ///< The first creature given to a combination.
inline constexpr int kSide = 0x80;       ///< Added for the side of a subject.
inline constexpr int kBaseMask = 0x7F;
} // namespace subjects

} // namespace jasper::effects
