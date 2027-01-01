/// @file
/// What a MIDI file's tracks hold while they become a song.
#pragma once

#include <cstdint>
#include <tuple>
#include <vector>

namespace jasper::audio::midi
{

/// What an event of a track is. At the same time a smaller number comes first.
enum class MidiKind
{
   Silent = 0x00,                  ///< Nothing: it only marks a time.
   EndOfTie = 0x01,                ///< A held note ends.
   Label = 0x11,
   LoopEnd = 0x12,
   LoopEndBegin = 0x13,            ///< A loop ends and the next begins.
   LoopBegin = 0x14,
   OriginalTimeSignature = 0x15,   ///< A time signature that starts off the grid of measures.
   WholeNoteMark = 0x16,           ///< A measure begins.
   Pattern = 0x17,                 ///< A measure that repeats an earlier one.
   TimeSignature = 0x18,
   Tempo = 0x19,
   Program = 0x21,                 ///< A new instrument.
   Controller = 0x22,
   Bend = 0x23,
   Note = 0x40,
   TimeSplit = 0xFE,               ///< A long wait is split here.
   End = 0xFF,                     ///< The track ends.
};

/// The length of a note that is held until its end is told.
inline constexpr int kHeld = -1;

/// An event of a track.
struct MidiEvent
{
   int64_t time;         ///< When it comes; later how long to wait after it.
   MidiKind kind;
   int note = 0;         ///< Its key.
   int first = 0;        ///< Its first value: velocity, controller, program.
   int64_t second = 0;   ///< Its second: length (kHeld for a held note), the controller's value, the speed.

   bool operator==(const MidiEvent&) const = default;

   /// The order of events.
   std::tuple<int64_t, int, int> order() const
   {
      return {time, static_cast<int>(kind) + (kind == MidiKind::Note ? note : 0),
              kind == MidiKind::EndOfTie ? note : 0};
   }

   bool is_before(const MidiEvent& other) const
   {
      return order() < other.order();
   }

   /// Whether a measure or a part of the song starts here.
   bool is_boundary() const
   {
      return kind == MidiKind::End || kind <= MidiKind::Pattern;
   }
};

using MidiEvents = std::vector<MidiEvent>;

} // namespace jasper::audio::midi
