/// @file
/// Follows what a track plays from its start to its end or its loop.
#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <vector>

#include "bytes.h"
#include "compilers/audio/song_format.h"

namespace jasper::audio
{

/// A command a track plays.
struct SongStep
{
   int64_t tick;                     ///< When.
   int at;                           ///< Where it stands in the song.
   int command;
   std::vector<int64_t> arguments;
};

/// What a track plays.
struct SongWalk
{
   /// Ticks followed unless told otherwise.
   static constexpr int64_t kTickLimit = 1 << 20;

   std::vector<SongStep> steps;         ///< In the order they are played.
   std::optional<int64_t> end_tick;     ///< When the track ends, or nothing.
   std::optional<int64_t> loop_tick;    ///< When it jumps back, or nothing.
   std::optional<int> loop_to;          ///< Where it jumps back to, or nothing.

   /// Follows a track; throws ManifestError when it leaves the song or repeats without waiting.
   /// @param start  where the track starts
   /// @param limit  ticks after which a track that neither ends nor loops is left
   static SongWalk follow(const Bytes& data, int start, int64_t limit = kTickLimit);

   /// The frame on which a song ends, or nothing when a track loops.
   static std::optional<int> frames_to_end(const std::vector<SongWalk>& tracks);
};

} // namespace jasper::audio
