/// @file
/// How a clip is played: a voice on its own, as games play cries and other short sounds.
#pragma once

#include <cstdint>
#include <limits>
#include <vector>

#include "audio/playback/played_sounds.h"
#include "compilers/audio/audio_rules.h"

namespace jasper::audio
{

struct ClipOptions
{
   static constexpr int kVolumeMax = 127;
   static constexpr int kPanLowest = -64;    ///< The left-most panning.
   static constexpr int kPanHighest = 63;    ///< The right-most one.
   static constexpr int kPitchSteps = 256;   ///< Of a key.

   int volume = kVolumeMax;
   int pan = 0;
   int pitch = rules::kDefaultKey * kPitchSteps;
   int hold = 0;          ///< Ticks until it is released.
   int release = 0;       ///< The release of its envelope.
   int chorus = 0;        ///< How far a second track is out of tune, or 0 for one track.
   int priority = 0;
   uint32_t offset = 0;   ///< Levels of the sample to leave out at the start.

   /// The song that plays it, with the commands that the engine writes for a clip.
   PlayedSong song_of(const PlayedVoice& voice) const;
};

/// A value a clip is played with.
struct ClipField
{
   const char* name;
   int ClipOptions::* member;
   int lowest;
   int highest;
   int usual;     ///< The one it has unless told otherwise.

   static const std::vector<ClipField>& all();
};

} // namespace jasper::audio
