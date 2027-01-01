/// @file
/// See midi_track_writer.h.
#include "compilers/audio/midi/midi_track_writer.h"

#include <algorithm>
#include <limits>
#include <utility>

#include "compilers/audio/midi/midi_patterns.h"
#include "compilers/audio/midi/midi_tempo.h"
#include "compilers/audio/song_format.h"
#include "compilers/manifests.h"

namespace jasper::audio::midi
{

namespace
{

constexpr int kNone = -1;
constexpr int kTempoDivisor = 2;

/// Numbers of the controllers.
enum Controller
{
   kModulation = 1,
   kVolume = 7,
   kPan = 10,
   kVariableA = 12,
   kOperation = 13,
   kAddress = 14,
   kTarget = 15,
   kVariableB = 16,
   kVariableLabel = 17,
   kBendRange = 20,
   kLfoSpeed = 21,
   kModulationType = 22,
   kFineTune = 24,
   kLfoDelay = 26,
   kExtendedA = 29,
   kSelect = 30,
   kExtendedB = 31,
   kPriorityA = 33,
   kPriorityB = 39,
};

/// @name What the select controller chooses, and the extended commands for it
///@{
constexpr int kSelectEchoVolume = 8;
constexpr int kSelectEchoLength = 9;
constexpr int kEchoVolume = 0;
constexpr int kEchoLength = 1;
///@}

/// Controllers that are a command each.
const std::map<int, int>& plain_controllers()
{
   static const std::map<int, int> all = {
      {kModulation, song_format::kModDepth}, {kPan, song_format::kPan}, {kBendRange, song_format::kBendRange},
      {kLfoSpeed, song_format::kLfoSpeed}, {kModulationType, song_format::kModType},
      {kFineTune, song_format::kFineTune}, {kLfoDelay, song_format::kLfoDelay},
   };
   return all;
}

int checked_length(int64_t ticks)
{
   int index = song_format::length_index(ticks);

   if (index < 0)
   {
      manifests::refuse(ticks, " ticks is not a length of the table");
   }

   return index;
}

} // namespace

std::string shown(const MidiLabel& label)
{
   const char* kind = label.first == LabelKind::Block ? "block" : label.first == LabelKind::Pattern ? "pattern" : "var";
   return message("('", kind, "', ", label.second, ")");
}

MidiTrackWriter::MidiTrackWriter(const MidiOptions& options) : options_(options)
{
}

TrackCode MidiTrackWriter::write(const TimedTrack& track)
{
   const MidiEvents& events = track.events;
   made_ = {};
   reset();
   auto first = std::ranges::find_if(events, [](const MidiEvent& one)
   {
      return one.kind == MidiKind::Note || (one.kind == MidiKind::Controller && one.first == kVolume);
   });

   if (first == events.end() || first->kind == MidiKind::Note)
   {
      // Nothing sets the volume before the first note.
      write_plain({song_format::kVolume, options_.volume});
   }

   write_wait(track.wait);
   write_plain({song_format::kTranspose, 0});
   int loop_block = 0;

   for (size_t i = 0; events[i].kind != MidiKind::End; i++)
   {
      const MidiEvent& event = events[i];
      bool ends_loop = event.kind == MidiKind::LoopEnd || event.kind == MidiKind::LoopEndBegin;
      bool begins_loop = event.kind == MidiKind::LoopBegin || event.kind == MidiKind::LoopEndBegin;
      end_pattern(event);

      if (ends_loop)
      {
         write_plain({song_format::kJump});
         write_target({LabelKind::Block, loop_block});
      }

      if (event.kind == MidiKind::Pattern)
      {
         write_plain({song_format::kCall});
         write_target({LabelKind::Pattern, event.second});

         while (!events[i + 1].is_boundary())
         {
            i++;
         }

         reset();
         continue;
      }

      write_event(event);
      loop_block = begins_loop ? block_ : loop_block;
   }

   write_plain({song_format::kEnd});
   return std::exchange(made_, {});
}

void MidiTrackWriter::write_event(const MidiEvent& event)
{
   switch (event.kind)
   {
   case MidiKind::Note:
      write_note(event);
      break;

   case MidiKind::EndOfTie:
      write_note_end(event);
      break;

   case MidiKind::Label:
   case MidiKind::LoopEnd:
   case MidiKind::LoopEndBegin:
   case MidiKind::LoopBegin:
      block_ = event.first + 1;
      write_label({LabelKind::Block, block_}, event.time);
      break;

   case MidiKind::WholeNoteMark:
      if ((event.second & kIsCalled) != 0)
      {
         write_label({LabelKind::Pattern, event.second & (kIsCalled - 1)}, 0);
         is_in_pattern_ = true;
      }

      write_wait(event.time);
      break;

   case MidiKind::Tempo:
      write_plain({song_format::kTempo, beats_per_minute(event.second) * options_.factor / kTempoDivisor});
      write_wait(event.time);
      break;

   case MidiKind::Program:
      write_running(event.time, song_format::kProgram, event.first);
      break;

   case MidiKind::Bend:
      write_running(event.time, song_format::kBend, event.second);
      break;

   case MidiKind::Controller:
      write_controller(event);
      break;

   default:
      write_wait(event.time);
      break;
   }
}

void MidiTrackWriter::write_note(const MidiEvent& event)
{
   bool is_held = event.second == kHeld;
   int length = is_held ? kHeld : round_down(event.second);
   int64_t extra = options_.exact_gate && !is_held ? event.second - length : 0;
   int velocity = round_velocity(event.first);
   int command = song_format::kNoteFirst + (is_held ? 0 : checked_length(length));
   bool is_new_key = !options_.compress || event.note != last_key_;
   bool is_new_velocity = !options_.compress || velocity != last_velocity_;
   std::vector<int64_t> arguments;

   if (!std::exchange(keeps_command_, false))
   {
      last_command_.clear();
   }

   if (is_new_key || is_new_velocity || extra > 0)
   {
      last_key_ = event.note;
      arguments.push_back(event.note);

      if (is_new_velocity || extra > 0)
      {
         last_velocity_ = velocity;
         arguments.push_back(velocity);
      }

      if (extra > 0)
      {
         arguments.push_back(extra);
      }
   }

   write_command(event.time, message("NOTE", length), command, arguments);
   key_changed_ = is_new_key;
}

void MidiTrackWriter::write_note_end(const MidiEvent& event)
{
   bool is_new_key = event.note != last_key_;
   std::vector<int64_t> arguments;

   if (!is_new_key || !key_changed_)
   {
      last_command_.clear();
   }

   if (is_new_key || !options_.compress)
   {
      arguments.push_back(event.note);
   }

   last_key_ = event.note;
   write_command(event.time, "NOTE_OFF", song_format::kNoteOff, arguments);
   key_changed_ = is_new_key;
}

void MidiTrackWriter::write_controller(const MidiEvent& event)
{
   int64_t value = event.second;

   if (auto plain = plain_controllers().find(event.first); plain != plain_controllers().end())
   {
      write_running(event.time, plain->second, value);
      return;
   }

   switch (event.first)
   {
   case kVolume:
      write_running(event.time, song_format::kVolume, value * options_.volume / MidiOptions::kFullVolume);
      return;

   case kVariableA:
   case kVariableB:
      write_variable(value);
      break;

   case kOperation:
      operation_ = value;
      break;

   case kAddress:
      address_ = value;
      break;

   case kTarget:
      label_ = value;
      break;

   case kVariableLabel:
      write_label({LabelKind::Variable, value}, event.time);
      return;

   case kExtendedA:
   case kExtendedB:
      if (selected_ == kSelectEchoVolume || selected_ == kSelectEchoLength)
      {
         // An extended command is always written in full.
         last_command_.clear();
         write_command(event.time, "EXT", song_format::kExtended,
                       {selected_ == kSelectEchoVolume ? kEchoVolume : kEchoLength, value});
         return;
      }

      break;

   case kSelect:
      // The player's own converter does not wait here either.
      selected_ = value;
      return;

   case kPriorityA:
   case kPriorityB:
      write_plain({song_format::kPriority, value});
      break;
   }

   write_wait(event.time);
}

void MidiTrackWriter::write_variable(int64_t value)
{
   if (operation_ >= song_format::kVariableOperations)
   {
      return;
   }

   write_plain({song_format::kVariable, operation_, address_, value});

   if (operation_ >= song_format::kVariableFirstJump)
   {
      write_target({LabelKind::Variable, label_});
   }
}

void MidiTrackWriter::end_pattern(const MidiEvent& event)
{
   if (!event.is_boundary())
   {
      return;
   }

   if (is_in_pattern_)
   {
      write_plain({song_format::kReturn});
   }

   is_in_pattern_ = false;
}

void MidiTrackWriter::reset()
{
   last_velocity_ = kNone;
   last_key_ = kNone;
   key_changed_ = false;
   keeps_command_ = false;
   last_command_.clear();
   is_in_pattern_ = false;
}

void MidiTrackWriter::write_label(const MidiLabel& label, int64_t wait)
{
   if (!made_.labels.try_emplace(label, made_.code.size()).second)
   {
      manifests::refuse("label ", shown(label), " defined twice");
   }

   write_wait(wait);
   reset();
}

void MidiTrackWriter::write_target(const MidiLabel& label)
{
   made_.targets.push_back({made_.code.size(), label});
   made_.code.resize(made_.code.size() + song_format::kTargetBytes);
}

void MidiTrackWriter::write_running(int64_t wait, int command, int64_t value)
{
   write_command(wait, song_format::command(command)->name, command, {value});
}

void MidiTrackWriter::write_command(int64_t wait, const std::string& name, int command,
                                    const std::vector<int64_t>& arguments)
{
   if (arguments.empty() || !options_.compress || last_command_ != name)
   {
      write_byte(command);
      last_command_ = name;
   }

   for (int64_t argument : arguments)
   {
      write_byte(argument);
   }

   write_wait(wait);
}

void MidiTrackWriter::write_plain(std::initializer_list<int64_t> values)
{
   for (int64_t value : values)
   {
      write_byte(value);
   }

   keeps_command_ = true;
   key_changed_ = true;
}

void MidiTrackWriter::write_wait(int64_t ticks)
{
   if (ticks > 0)
   {
      write_plain({song_format::kWaitFirst + checked_length(ticks)});
   }
}

void MidiTrackWriter::write_byte(int64_t value)
{
   if (value < 0 || value > std::numeric_limits<uint8_t>::max())
   {
      manifests::refuse("byte value ", value, " out of range");
   }

   made_.code.push_back(static_cast<uint8_t>(value));
}

} // namespace jasper::audio::midi
