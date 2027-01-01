/// @file
/// Writes the commands of a track, leaving out what the player still knows.
#pragma once

#include <cstdint>
#include <initializer_list>
#include <map>
#include <string>
#include <utility>
#include <vector>

#include "bytes.h"
#include "compilers/audio/midi/midi_timing.h"

namespace jasper::audio::midi
{

/// What a label of a track marks.
enum class LabelKind
{
   Block,      ///< A part of the song.
   Pattern,    ///< A measure that is called.
   Variable,   ///< A place a variable command goes to.
};

using MidiLabel = std::pair<LabelKind, int64_t>;

/// A label as messages write it.
std::string shown(const MidiLabel& label);

/// The bytes of a track, its labels and where it goes to them.
struct TrackCode
{
   struct Target
   {
      size_t at;
      MidiLabel label;
   };

   Bytes code;
   std::map<MidiLabel, size_t> labels;
   std::vector<Target> targets;
};

/// What a controller chose stays from one track to the next.
class MidiTrackWriter
{
public:
   /// @param options  must outlive this; its volume is a byte
   explicit MidiTrackWriter(const MidiOptions& options);

   TrackCode write(const TimedTrack& track);

private:
   void write_event(const MidiEvent& event);
   void write_note(const MidiEvent& event);
   void write_note_end(const MidiEvent& event);
   void write_controller(const MidiEvent& event);
   void write_variable(int64_t value);
   void end_pattern(const MidiEvent& event);
   void reset();
   void write_label(const MidiLabel& label, int64_t wait);
   void write_target(const MidiLabel& label);
   void write_running(int64_t wait, int command, int64_t value);

   /// A command whose byte is left out when it was the last one. Without arguments it cannot be.
   void write_command(int64_t wait, const std::string& name, int command, const std::vector<int64_t>& arguments);
   void write_plain(std::initializer_list<int64_t> values);
   void write_wait(int64_t ticks);
   void write_byte(int64_t value);

   const MidiOptions& options_;
   TrackCode made_;
   std::string last_command_;   ///< Its name, empty when it may not be left out.
   bool keeps_command_ = false;
   int last_key_ = 0;
   int last_velocity_ = 0;
   bool key_changed_ = false;
   bool is_in_pattern_ = false;
   int block_ = 0;

   /// @name What controllers chose
   ///@{
   int64_t selected_ = 0;
   int64_t operation_ = 0;
   int64_t address_ = 0;
   int64_t label_ = 0;
   ///@}
};

} // namespace jasper::audio::midi
