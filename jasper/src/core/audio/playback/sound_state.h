/// @file
/// What the audio core does in one frame: its players, tracks and channels.
#pragma once

#include <cstdint>
#include <vector>

namespace jasper::audio
{

/// The place of the first tone channel; those for samples come before.
inline constexpr int kFirstToneChannel = 12;

/// @name The bits of a player's status
///@{
inline constexpr uint32_t kPlayerPaused = 0x80000000;   ///< It is paused or done.
inline constexpr uint32_t kPlayerTracks = 0xFFFF;       ///< Which tracks run.
///@}

/// @name The bits of a channel's status
///@{
inline constexpr int kChannelStart = 0x80;
inline constexpr int kChannelStop = 0x40;
inline constexpr int kChannelDecoder = 0x20;
inline constexpr int kChannelLoop = 0x10;
inline constexpr int kChannelEcho = 0x04;
inline constexpr int kChannelPhase = 0x03;
inline constexpr int kChannelOn = kChannelStart | kChannelStop | kChannelEcho | kChannelPhase;   ///< It sounds.
///@}

/// Whether a player with a status plays.
constexpr bool is_playing(uint32_t status)
{
   return (status & kPlayerTracks) != 0 && (status & kPlayerPaused) == 0;
}

struct PlayerState
{
   int sound;           ///< The sound it plays.
   uint32_t status;     ///< Its running tracks, one bit each, and the paused bit.
   uint32_t clock;      ///< Its ticks so far.
   int priority;
};

struct TrackState
{
   int key;             ///< Its last key.
   int velocity;        ///< Its last velocity.
   int volume;
   int program;
   int offset;          ///< Its place in the song.
   bool is_running;     ///< Whether it has not run its end.
};

struct ChannelState
{
   int index;           ///< Its number; the tones' start at kFirstToneChannel.
   int status;          ///< 0 when it is idle.
   int track;           ///< Its track, counted from 1 over all players, or 0.
   int key;             ///< The key it sounds at.
   int velocity;        ///< Its note's velocity.
   int priority;
   int level;           ///< The level of its envelope.

   bool is_on() const
   {
      return (status & kChannelOn) != 0;
   }
};

/// What everything does in one frame.
struct SoundFrame
{
   int frame;                             ///< The frame, from 1.
   std::vector<PlayerState> players;      ///< The clips' last.
   std::vector<TrackState> tracks;        ///< The tracks of all players.
   std::vector<ChannelState> channels;    ///< The channels in use.
};

/// A track's player and its number there.
struct TrackPlace
{
   int player;
   int track;
};

} // namespace jasper::audio
