/// @file
/// A sound as the console plays it, with what players, tracks and channels did in each frame.
#pragma once

#include <cstdint>
#include <optional>
#include <span>
#include <string>
#include <utility>
#include <vector>

#include "audio/playback/sound_state.h"
#include "bytes.h"

namespace jasper::audio
{

/// How long a sound is played, and how it is mixed.
struct RenderOptions
{
   /// Frames a second, to turn seconds into frames.
   static constexpr int kFramesPerSecond = 60;

   static constexpr int kUsualSeconds = 30;
   static constexpr int kUsualTail = 30;

   int seconds = kUsualSeconds;   ///< The most seconds; songs that loop go on this long.
   int tail = kUsualTail;         ///< Frames after the end, to hear the last notes fade.
   bool is_mono = false;          ///< Whether both sides are the same.
   bool is_fine = false;          ///< Whether it is mixed finer than the console does: 4 times the samples, in 16 bits.

   /// The most frames.
   int frames() const;
};

/// When a sound ended.
struct SoundEnd
{
   std::optional<int> frame = {};          ///< The frame in which its last track ran its end.
   std::optional<int> status_frame = {};   ///< The first frame in which its player showed the end.
};

struct SoundRender
{
   /// Left and right.
   static constexpr int kSides = 2;

   std::string what;                   ///< What was played.
   int rate = 0;                       ///< Samples a second.
   int samples_per_frame = 0;          ///< Of a side.
   std::vector<int16_t> samples;       ///< Left and right in turn.
   std::vector<SoundFrame> frames;     ///< What happened in each. The first is empty: the sound starts in the second.
   std::vector<TrackPlace> owners;     ///< The player of each track; a channel's track counts from 1.
   SoundEnd end;

   /// Its length.
   double seconds() const;

   /// The frame, from 1, that is heard at a time.
   int frame_at(double at_seconds) const;

   /// A line about it.
   std::string summary() const;

   /// Tracks that have not run their end, of one player or of all.
   /// @param frame  the place of the frame in `frames`
   int tracks_running(int frame, std::optional<int> player = std::nullopt) const;

   /// The lowest and highest sample of each of so many equal parts, to draw it.
   std::vector<std::pair<int, int>> peaks(int parts) const;

   /// It as a WAV file.
   Bytes to_wav() const;

   /// Stereo samples as a WAV file.
   static Bytes to_wav(int rate, std::span<const int16_t> samples);
};

} // namespace jasper::audio
