/// @file
/// Samples, voices and songs as the audio core plays them.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "audio/playback/tone_model.h"
#include "bytes.h"

namespace jasper::audio
{

/// What a voice plays, in the order of the engine's numbers.
enum class VoiceKind : uint8_t
{
   None,
   Sample,
   SquareSweep,
   Square,
   Wave,
   Noise,
   Split,
   Drums,
};

/// A sample ready to play.
struct PlayedSample
{
   std::vector<int8_t> levels;    ///< Its levels, with the one that follows the last (playback looks one ahead).
   int length = 0;                ///< Its levels without that one.
   int loop_start = 0;
   bool is_looped = false;
   bool is_compressed = false;    ///< Whether it is stored compressed.
   int64_t pitch = 0;             ///< As the manifest has it.

   /// A level. Backwards playback also reads the byte before the first one, which is the top byte of the length.
   int at(int position) const
   {
      constexpr int kLengthTopShift = 24;
      return position >= 0 ? levels[position] : static_cast<int8_t>(length >> kLengthTopShift);
   }
};

/// A voice ready to play. What it points at belongs to the SoundBank it is from.
struct PlayedVoice
{
   VoiceKind kind = VoiceKind::None;
   bool is_fixed_rate = false;
   bool is_reversed = false;
   bool has_even_pitch = false;
   int key = 0;
   int length = 0;
   int pan_sweep = 0;   ///< The sweep of the first square channel, or the panning of a drum.
   int shape = 0;       ///< The duty of a square, or the period of the noise.
   int attack = 0;
   int decay = 0;
   int sustain = 0;
   int release = 0;
   const PlayedSample* sample = nullptr;
   const ToneModel::Wave* wave = nullptr;
   const std::string* set = nullptr;              ///< The set that a split or drum voice picks from.
   const std::vector<int>* keymap = nullptr;      ///< The voice of that set for each key, of a split voice.

   bool is_tone() const
   {
      return kind >= VoiceKind::SquareSweep && kind <= VoiceKind::Noise;
   }

   bool is_choice() const
   {
      return kind == VoiceKind::Split || kind == VoiceKind::Drums;
   }
};

/// A song ready to play.
struct PlayedSong
{
   Bytes data = {};                     ///< Its commands.
   std::vector<int> tracks = {};        ///< Where its tracks start.
   int priority = 0;
   std::optional<int> reverb = {};      ///< The reverb it sets, or nothing.
   const std::string* set = nullptr;    ///< The instrument set of its programs, or null for one voice.
   PlayedVoice voice = {};              ///< The voice of every program when it has no set.
};

} // namespace jasper::audio
