/// @file
/// The bits and steps the parts of the audio core share.
#pragma once

#include <cstdint>

namespace jasper::audio
{

/// @name The bits of a track's flags
///@{
inline constexpr int kTrackExists = 0x80;
inline constexpr int kTrackStart = 0x40;
inline constexpr int kTrackChanges = 0x0F;
inline constexpr int kVolumeSet = 0x01;
inline constexpr int kVolumeChanged = 0x03;
inline constexpr int kPitchSet = 0x04;
inline constexpr int kPitchChanged = 0x0C;
///@}

/// @name What a tone channel has to write
///@{
inline constexpr int kToneVolume = 1;
inline constexpr int kTonePitch = 2;
///@}

/// @name The parts of an envelope, in a channel's status
///@{
inline constexpr int kPhaseAttack = 3;
inline constexpr int kPhaseDecay = 2;
inline constexpr int kPhaseSustain = 1;
inline constexpr int kPhaseRelease = 0;
///@}

inline constexpr int kTonePanBase = 0x11;
inline constexpr int kTempoStart = 150;    ///< Beats a minute; a tick for each frame.
inline constexpr int kByteMask = 0xFF;
inline constexpr int kLevelMax = 255;
inline constexpr int kTwice = 2;

/// A byte as a number with a sign.
constexpr int signed_byte(int value)
{
   return static_cast<int8_t>(value);
}

} // namespace jasper::audio
