/// @file
/// See sound_core.h: players and tracks, the songs' commands, notes and what changes them.
#include <algorithm>
#include <limits>

#include "audio/playback/sound_bits.h"
#include "audio/playback/sound_core.h"
#include "collections.h"
#include "errors.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

using namespace song_format;

constexpr int kCommandsMax = 1 << 16;
constexpr int kSignedOffset = 64;
constexpr int kStartBytes = 4;
constexpr int kByteBits = bytes::kBitsPerByte;

/// @name What a track starts with
///@{
constexpr int kStartBendRange = 2;
constexpr int kStartVolumeScale = 64;
constexpr int kStartLfoSpeed = 22;
///@}

/// @name The panning of a drum and the sweep of a square, which share a field
///@{
constexpr int kDrumHasPan = 0x80;
constexpr int kDrumPanMiddle = 0xC0;
constexpr int kSweepOff = 0x08;
constexpr int kSweepTime = 0x70;
///@}

/// @name The operations of the variable command
///@{
constexpr int kVariableMask = kVariables - 1;
constexpr int kOperationsWithValue = 3;   ///< Set, add and subtract.
constexpr int kComparisons = 6;
///@}

/// The extended commands.
enum Further : int
{
   kEchoVolume,
   kEchoLength,
   kRelease,
   kHold,
   kStart,
   kAttack,
   kDecay,
   kSustain,
   kLength,
   kSweep,
};

/// What the slow wave of a track changes.
enum Modulation : int
{
   kModPitch,
   kModVolume,
   kModPan,
};

/// @name The slow wave
///@{
constexpr int kLfoQuarter = 64;
constexpr int kLfoHalf = 128;
constexpr int kLfoShift = 6;
constexpr int kModPitchStep = 16;
constexpr int kPitchSteps = 4;
///@}

/// @name Volumes
///@{
constexpr int kVolumeScaleShift = 5;
constexpr int kModVolumeShift = 7;
constexpr int kSideShift = 8;
constexpr int kChannelVolumeShift = 14;
constexpr int kSideMiddle = 128;
constexpr int kSideMax = 127;
///@}

/// @name Pitches
///@{
constexpr int kSampleKeyMax = 178;
constexpr int kOctavesMax = 14;
constexpr int kFractionTopShift = 24;
constexpr int kProductShift = 32;
constexpr int kToneKeyMin = 36;
constexpr int kToneKeyMax = 130;
constexpr int kToneFrequencyBase = 2048;
constexpr int kNoiseKeyMin = 21;
///@}

/// 2^31 times the frequency of each key of an octave.
constexpr std::array<uint32_t, kOctave> kKeyFactors = {
   2147483648, 2275179671, 2410468894, 2553802834, 2705659852, 2866546760,
   3037000500, 3217589947, 3408917802, 3611622603, 3826380858, 4053909305,
};

/// The tone channels' frequencies of the lowest octave.
constexpr std::array<int, kOctave> kToneKeys = {-2004, -1891, -1785, -1685, -1591, -1501,
                                                -1417, -1337, -1262, -1192, -1125, -1062};

/// The noise channel's register for each key: a shift and a divisor.
constexpr std::array<uint8_t, 60> kNoiseKeys = {
   0xD7, 0xD6, 0xD5, 0xD4, 0xC7, 0xC6, 0xC5, 0xC4, 0xB7, 0xB6, 0xB5, 0xB4, 0xA7, 0xA6, 0xA5, 0xA4,
   0x97, 0x96, 0x95, 0x94, 0x87, 0x86, 0x85, 0x84, 0x77, 0x76, 0x75, 0x74, 0x67, 0x66, 0x65, 0x64,
   0x57, 0x56, 0x55, 0x54, 0x47, 0x46, 0x45, 0x44, 0x37, 0x36, 0x35, 0x34, 0x27, 0x26, 0x25, 0x24,
   0x17, 0x16, 0x15, 0x14, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x00,
};

/// The byte at a place. A song that runs past its last byte ends there.
int peek(const Bytes& data, int offset)
{
   return static_cast<size_t>(offset) < data.size() ? data[static_cast<size_t>(offset)] : kEnd;
}

/// The next byte, which is then read.
int take(const Bytes& data, int& offset)
{
   return peek(data, offset++);
}

int take_word(const Bytes& data, int& offset)
{
   int low = take(data, offset);
   return low | take(data, offset) << kByteBits;
}

/// Goes to the address that follows, or past it.
void jump(const Bytes& data, int& offset, bool is_taken)
{
   int target = take_word(data, offset);
   offset = is_taken ? target : offset;
}

/// How fast a sample plays at a key.
/// @param pitch  the sample's
/// @param fine   256ths of the way to the next key
uint32_t sample_frequency(int64_t pitch, int key, int fine)
{
   if (key > kSampleKeyMax)
   {
      key = kSampleKeyMax;
      fine = kByteMask;
   }

   auto factor = [](int one) -> uint64_t
   {
      return kKeyFactors[static_cast<size_t>(one % kOctave)] >> (kOctavesMax - one / kOctave);
   };
   uint64_t low = factor(key);
   uint64_t part = static_cast<uint64_t>(fine) << kFractionTopShift;
   uint64_t between = low + ((factor(key + 1) - low) * part >> kProductShift);
   return static_cast<uint32_t>(static_cast<uint64_t>(pitch) * between >> kProductShift);
}

/// The register value of a tone at a key.
uint32_t tone_frequency(VoiceKind kind, int key, int fine)
{
   if (kind == VoiceKind::Noise)
   {
      return kNoiseKeys[static_cast<size_t>(std::clamp<int>(key - kNoiseKeyMin, 0, std::size(kNoiseKeys) - 1))];
   }

   if (key < kToneKeyMin)
   {
      key = 0;
      fine = 0;
   }
   else if (key - kToneKeyMin > kToneKeyMax)
   {
      key = kToneKeyMax;
      fine = kByteMask;
   }
   else
   {
      key -= kToneKeyMin;
   }

   auto frequency = [](int one) { return kToneKeys[static_cast<size_t>(one % kOctave)] >> (one / kOctave); };
   int low = frequency(key);
   return static_cast<uint32_t>(low + (fine * (frequency(key + 1) - low) >> kByteBits) + kToneFrequencyBase);
}

/// Whether a comparison of the variable command holds.
bool compares(int comparison, int left, int right)
{
   enum Comparison : int
   {
      kEqual,
      kOther,
      kMore,
      kNotLess,
      kNotMore,
   };

   switch (comparison)
   {
   case kEqual:
      return left == right;

   case kOther:
      return left != right;

   case kMore:
      return left > right;

   case kNotLess:
      return left >= right;

   case kNotMore:
      return left <= right;

   default:
      return left < right;
   }
}

} // namespace

void SoundCore::run_player(Player& player)
{
   if ((player.status & kPlayerPaused) != 0)
   {
      return;
   }

   int left = player.tempo_left + player.tempo;

   for (; left >= kTempoStart; left -= kTempoStart)
   {
      uint32_t running = 0;

      for (int i = 0; i < player.count; i++)
      {
         Track& track = tracks_[player.first + i];

         if ((track.flags & kTrackExists) != 0)
         {
            running |= 1u << i;
            run_track(player, track, player.first + i + 1);
         }
      }

      player.clock++;

      if (running == 0)
      {
         player.tempo_left = left;
         player.status = kPlayerPaused;
         return;
      }

      player.status = running;
   }

   player.tempo_left = left;

   for (Track& track : std::span(tracks_).subspan(player.first, player.count))
   {
      if ((track.flags & kTrackExists) != 0 && (track.flags & kTrackChanges) != 0)
      {
         change_channels(track);
      }
   }
}

void SoundCore::run_track(Player& player, Track& track, int rank)
{
   for (int i = track.channel, next = kNone; i != kNone; i = next)
   {
      Channel& channel = channels_[i];
      next = channel.next;

      if ((channel.status & kChannelOn) == 0)
      {
         unlink(channel);
      }
      else if (channel.gate > 0 && --channel.gate == 0)
      {
         channel.status |= kChannelStop;
      }
   }

   if ((track.flags & kTrackStart) != 0)
   {
      // Everything but its place in the song and the calls starts anew.
      Track fresh;
      fresh.voice.kind = VoiceKind::SquareSweep;
      fresh.stack = track.stack;
      fresh.offset = track.offset;
      fresh.flags = kTrackExists;
      fresh.bend_range = kStartBendRange;
      fresh.volume_scale = kStartVolumeScale;
      fresh.lfo_speed = kStartLfoSpeed;
      track = fresh;
   }

   const Bytes& data = player.song.data;

   for (int commands = 0; track.wait == 0; commands++)
   {
      if (commands == kCommandsMax)
      {
         throw DocumentError(message("track ", rank - player.first - 1, " goes in a circle without a wait"));
      }

      int command = peek(data, track.offset);

      if (command < kCommandFirst)
      {
         command = track.running;
      }
      else
      {
         track.offset++;

         if (command < kWaitFirst || command >= kProgram)
         {
            track.running = command;
         }
      }

      if (command < kCommandFirst)
      {
         end(track);
      }
      else if (is_note(command))
      {
         play_note(player, track, rank, at(lengths(), command - kNoteFirst));
      }
      else if (is_wait(command))
      {
         track.wait = at(lengths(), command - kWaitFirst);
      }
      else
      {
         run_command(player, track, command);
      }

      if (track.flags == 0)
      {
         return;
      }
   }

   track.wait--;
   run_lfo(track);
}

void SoundCore::run_lfo(Track& track)
{
   if (track.lfo_speed == 0 || track.mod_depth == 0)
   {
      return;
   }

   if (track.lfo_delay_left > 0)
   {
      track.lfo_delay_left--;
      return;
   }

   track.lfo_phase = (track.lfo_phase + track.lfo_speed) & kByteMask;
   bool is_rising = signed_byte(track.lfo_phase - kLfoQuarter) < 0;
   int wave = is_rising ? signed_byte(track.lfo_phase) : kLfoHalf - track.lfo_phase;
   int mod = signed_byte(track.mod_depth * wave >> kLfoShift);

   if (mod != track.mod)
   {
      track.mod = mod;
      track.flags |= track.mod_type == kModPitch ? kPitchChanged : kVolumeChanged;
   }
}

PlayedVoice SoundCore::voice_of(const PlayedSong& song, int program)
{
   return song.set != nullptr ? bank_.voice_at(*song.set, program) : song.voice;
}

void SoundCore::run_command(Player& player, Track& track, int command)
{
   const Bytes& data = player.song.data;
   int& offset = track.offset;

   switch (command)
   {
   case kJump:
      jump(data, offset, true);
      break;

   case kCall:
      if (track.depth < kCallsMax)
      {
         track.stack[track.depth++] = offset + kTargetBytes;
         jump(data, offset, true);
      }
      else
      {
         end(track);
      }

      break;

   case kReturn:
      if (track.depth > 0)
      {
         offset = track.stack[--track.depth];
      }

      break;

   case kRepeat:
   {
      int times = take(data, offset);
      bool is_again = times == 0;

      if (!is_again)
      {
         track.repeat = (track.repeat + 1) & kByteMask;
         is_again = track.repeat < times;
         track.repeat = is_again ? track.repeat : 0;
      }

      jump(data, offset, is_again);
      break;
   }

   case kVariable:
      run_variable(track, data);
      break;

   case kPriority:
      track.priority = take(data, offset);
      break;

   case kTempo:
      player.tempo = take(data, offset) * kTwice;
      break;

   case kTranspose:
      track.transpose = signed_byte(take(data, offset));
      track.flags |= kPitchChanged;
      break;

   case kProgram:
      track.program = take(data, offset);
      track.voice = voice_of(player.song, track.program);
      break;

   case kVolume:
      track.volume = take(data, offset);
      track.flags |= kVolumeChanged;
      break;

   case kPan:
      track.pan = signed_byte(take(data, offset) - kSignedOffset);
      track.flags |= kVolumeChanged;
      break;

   case kBend:
      track.bend = signed_byte(take(data, offset) - kSignedOffset);
      track.flags |= kPitchChanged;
      break;

   case kBendRange:
      track.bend_range = take(data, offset);
      track.flags |= kPitchChanged;
      break;

   case kLfoSpeed:
      track.lfo_speed = take(data, offset);
      clear_mod(track, track.lfo_speed == 0);
      break;

   case kLfoDelay:
      track.lfo_delay = take(data, offset);
      break;

   case kModDepth:
      track.mod_depth = take(data, offset);
      clear_mod(track, track.mod_depth == 0);
      break;

   case kModType:
   {
      int type = take(data, offset);
      track.flags |= type == track.mod_type ? 0 : kVolumeChanged | kPitchChanged;
      track.mod_type = type;
      break;
   }

   case kFineTune:
      track.tune = signed_byte(take(data, offset) - kSignedOffset);
      track.flags |= kPitchChanged;
      break;

   case kExtended:
      run_further(track, data);
      break;

   case kNoteOff:
      release_note(track, data);
      break;

   default:
      end(track);
      break;
   }
}

void SoundCore::run_variable(Track& track, const Bytes& data)
{
   int operation = take(data, track.offset);
   int& variable = variables_[take(data, track.offset) & kVariableMask];
   int value = take(data, track.offset);
   int other = variables_[value & kVariableMask];

   if (operation < kVariableFirstJump)
   {
      int right = operation < kOperationsWithValue ? value : other;
      int kind = operation % kOperationsWithValue;
      variable = (kind == 0 ? right : kind == 1 ? variable + right : variable - right) & kByteMask;
   }
   else if (operation < kVariableOperations)
   {
      int comparison = operation - kVariableFirstJump;
      int right = comparison < kComparisons ? value : other;
      jump(data, track.offset, compares(comparison % kComparisons, variable, right));
   }
}

void SoundCore::run_further(Track& track, const Bytes& data)
{
   int command = take(data, track.offset);
   PlayedVoice& voice = track.voice;

   switch (command)
   {
   case kEchoVolume:
      track.echo_volume = take(data, track.offset);
      break;

   case kEchoLength:
      track.echo_length = take(data, track.offset);
      break;

   case kAttack:
   case kDecay:
   case kSustain:
   case kRelease:
   {
      int value = take(data, track.offset);
      int& part = command == kAttack ? voice.attack : command == kDecay ? voice.decay
                : command == kSustain ? voice.sustain : voice.release;
      part = voice.kind == VoiceKind::Split ? part : value;
      break;
   }

   case kHold:
   {
      // The command runs again on each tick until it has waited long enough.
      int before = track.offset - kTargetBytes;
      int ticks = take_word(data, track.offset);

      if (track.hold < ticks)
      {
         track.hold++;
         track.offset = before;
         track.wait = 1;
      }
      else
      {
         track.hold = 0;
      }

      break;
   }

   case kStart:
      track.start_offset = 0;

      for (int i = 0; i < kStartBytes; i++)
      {
         track.start_offset |= static_cast<uint32_t>(take(data, track.offset)) << i * kByteBits;
      }

      break;

   case kLength:
      voice.length = take(data, track.offset);
      break;

   case kSweep:
      voice.pan_sweep = take(data, track.offset);
      break;

   default:
      end(track);
      break;
   }
}

void SoundCore::end(Track& track)
{
   for (int i = track.channel; i != kNone; i = channels_[i].next)
   {
      Channel& channel = channels_[i];

      if ((channel.status & kChannelOn) != 0)
      {
         channel.status |= kChannelStop;
      }

      unlink(channel);
   }

   track.flags = 0;
}

void SoundCore::release_note(Track& track, const Bytes& data)
{
   if (peek(data, track.offset) < kCommandFirst)
   {
      track.key = take(data, track.offset);
   }

   for (int i = track.channel; i != kNone; i = channels_[i].next)
   {
      Channel& channel = channels_[i];

      if ((channel.status & (kChannelStart | kChannelPhase)) != 0 && (channel.status & kChannelStop) == 0 &&
          channel.played_key == track.key)
      {
         channel.status |= kChannelStop;
         break;
      }
   }
}

void SoundCore::clear_mod(Track& track, bool is_off)
{
   if (is_off)
   {
      track.mod = 0;
      track.lfo_phase = 0;
      track.flags |= track.mod_type == kModPitch ? kPitchChanged : kVolumeChanged;
   }
}

void SoundCore::play_note(Player& player, Track& track, int rank, int length)
{
   const Bytes& data = player.song.data;
   track.gate = length;

   // A key, a velocity and further ticks may follow; what is missing stays as it was.
   auto has_more = [&] { return peek(data, track.offset) < kCommandFirst; };

   if (has_more())
   {
      track.key = take(data, track.offset);

      if (has_more())
      {
         track.velocity = take(data, track.offset);

         if (has_more())
         {
            track.gate = (track.gate + take(data, track.offset)) & kByteMask;
         }
      }
   }

   PlayedVoice voice = track.voice;
   int key = track.key;
   int drum_pan = 0;

   if (voice.kind == VoiceKind::Split)
   {
      voice = bank_.voice_at(*voice.set, at(*voice.keymap, key));
   }
   else if (voice.kind == VoiceKind::Drums)
   {
      voice = bank_.voice_at(*voice.set, key);
      key = voice.key;
      bool has_pan = (voice.pan_sweep & kDrumHasPan) != 0;
      drum_pan = has_pan ? signed_byte((voice.pan_sweep - kDrumPanMiddle) * kTwice) : 0;
   }

   if (voice.is_choice() || voice.kind == VoiceKind::None)
   {
      return;
   }

   int priority = std::min(player.priority + track.priority, rules::kMaxPriority);
   int chosen = voice.is_tone() ? free_tone(voice.kind, priority, rank) : free_channel(priority, rank);

   if (chosen != kNone)
   {
      start_note(track, chosen, voice, key, drum_pan, priority, rank);
   }
}

void SoundCore::start_note(Track& track, int chosen, const PlayedVoice& voice, int key, int drum_pan, int priority,
                           int rank)
{
   Channel& channel = channels_[chosen];
   unlink(channel);
   channel.previous = kNone;
   channel.next = track.channel;

   if (track.channel != kNone)
   {
      channels_[track.channel].previous = chosen;
   }

   track.channel = chosen;
   channel.track = rank;
   track.lfo_delay_left = track.lfo_delay;
   clear_mod(track, track.lfo_delay != 0);
   reckon(track);

   channel.voice = voice;
   channel.gate = track.gate;
   channel.played_key = track.key;
   channel.velocity = track.velocity;
   channel.priority = priority;
   channel.key = key;
   channel.drum_pan = drum_pan;
   channel.attack = voice.attack;
   channel.decay = voice.decay;
   channel.sustain = voice.sustain;
   channel.release = voice.release;
   channel.echo_volume = track.echo_volume;
   channel.echo_length = track.echo_length;
   set_sides(channel, track);
   channel.frequency = frequency_of(channel, track);

   if (voice.is_tone())
   {
      bool is_swept = (voice.pan_sweep & kDrumHasPan) == 0 && (voice.pan_sweep & kSweepTime) != 0;
      channel.length = voice.length;
      channel.sweep = is_swept ? voice.pan_sweep : kSweepOff;
   }
   else
   {
      channel.count = track.start_offset;
   }

   channel.status = kChannelStart;
   track.flags &= ~kTrackChanges;
}

int SoundCore::free_tone(VoiceKind kind, int priority, int rank) const
{
   int chosen = kFirstToneChannel + static_cast<int>(kind) - static_cast<int>(VoiceKind::SquareSweep);
   const Channel& channel = channels_[chosen];
   bool is_taken = (channel.status & kChannelOn) != 0 && (channel.status & kChannelStop) == 0;
   bool is_ours = channel.priority < priority || (channel.priority == priority && channel.track >= rank);
   return !is_taken || is_ours ? chosen : kNone;
}

int SoundCore::free_channel(int priority, int rank) const
{
   int found = kNone;
   int best_priority = priority;
   int best_track = rank;
   bool has_released = false;

   for (int i = 0; i < bank_.channels(); i++)
   {
      const Channel& channel = channels_[i];

      if ((channel.status & kChannelOn) == 0)
      {
         return i;
      }

      bool is_released = (channel.status & kChannelStop) != 0;
      bool is_first_released = is_released && !has_released;
      bool is_better = channel.priority < best_priority ||
                       (channel.priority == best_priority && channel.track >= best_track);

      if (is_first_released || (is_released == has_released && is_better))
      {
         has_released = is_released;
         best_priority = channel.priority;
         best_track = channel.track;
         found = i;
      }
   }

   return found;
}

void SoundCore::reckon(Track& track)
{
   if ((track.flags & kVolumeSet) != 0)
   {
      int volume = track.volume * track.volume_scale >> kVolumeScaleShift;
      int pan = track.pan * kTwice;

      if (track.mod_type == kModVolume)
      {
         volume = volume * (track.mod + kSideMiddle) >> kModVolumeShift;
      }
      else if (track.mod_type == kModPan)
      {
         pan += track.mod;
      }

      pan = std::clamp(pan, -kSideMiddle, kSideMax);
      track.right = (pan + kSideMiddle) * volume >> kSideShift & kByteMask;
      track.left = (kSideMax - pan) * volume >> kSideShift & kByteMask;
   }

   if ((track.flags & kPitchSet) != 0)
   {
      int pitch = (track.tune + track.bend * track.bend_range) * kPitchSteps + (track.transpose << kByteBits);
      pitch += track.mod_type == kModPitch ? track.mod * kModPitchStep : 0;
      track.key_offset = signed_byte(pitch >> kByteBits);
      track.pitch_offset = pitch & kByteMask;
   }

   track.flags &= ~(kVolumeSet | kPitchSet);
}

void SoundCore::set_sides(Channel& channel, const Track& track)
{
   int right = channel.velocity * (kSideMiddle + channel.drum_pan) * track.right;
   int left = channel.velocity * (kSideMax - channel.drum_pan) * track.left;
   channel.right = std::min(right >> kChannelVolumeShift, kLevelMax);
   channel.left = std::min(left >> kChannelVolumeShift, kLevelMax);
}

void SoundCore::change_channels(Track& track)
{
   reckon(track);

   for (int i = track.channel, next = kNone; i != kNone; i = next)
   {
      Channel& channel = channels_[i];
      next = channel.next;

      if ((channel.status & kChannelOn) == 0)
      {
         unlink(channel);
         continue;
      }

      if ((track.flags & kVolumeChanged) != 0)
      {
         set_sides(channel, track);
         channel.changes |= kToneVolume;
      }

      if ((track.flags & kPitchChanged) != 0)
      {
         channel.frequency = frequency_of(channel, track);
         channel.changes |= kTonePitch;
      }
   }

   track.flags &= ~kTrackChanges;
}

uint32_t SoundCore::frequency_of(const Channel& channel, const Track& track)
{
   int key = std::max(channel.key + track.key_offset, 0);
   return channel.voice.is_tone() ? tone_frequency(channel.voice.kind, key, track.pitch_offset)
                                  : sample_frequency(channel.voice.sample->pitch, key, track.pitch_offset);
}

} // namespace jasper::audio
