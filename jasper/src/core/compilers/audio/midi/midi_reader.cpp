/// @file
/// See midi_reader.h.
#include "compilers/audio/midi/midi_reader.h"

#include <algorithm>
#include <limits>
#include <map>

#include "compilers/audio/midi/midi_options.h"
#include "compilers/audio/midi/midi_timing.h"
#include "compilers/manifests.h"
#include "numbers.h"

namespace jasper::audio::midi
{

namespace
{

constexpr size_t kNameBytes = 4;
constexpr int kHeaderLength = 6;
constexpr size_t kHeaderBytes = 14;

/// @name The first byte of an event
///@{
constexpr int kStatus = 0x80;   ///< The first number that is no value.
constexpr int kSystem = 0xF0;
constexpr int kMeta = 0xFF;
constexpr int kChannelMask = 0x0F;
constexpr int kKindShift = 4;
///@}

/// @name Kinds of a channel's events
///@{
constexpr int kNoteOff = 0x8;
constexpr int kNoteOn = 0x9;
constexpr int kControl = 0xB;
constexpr int kProgram = 0xC;
constexpr int kPressure = 0xD;
constexpr int kBend = 0xE;
///@}

/// @name Kinds of events about the whole file
///@{
constexpr int kTextFirst = 1;
constexpr int kTextLast = 7;
constexpr int kEndOfTrack = 0x2F;
constexpr int kTempo = 0x51;
constexpr int kTimeSignature = 0x58;
///@}

constexpr size_t kTempoBytes = 3;
constexpr size_t kTimeSignatureBytes = 4;
constexpr size_t kMarkerLength = 2;
constexpr int kExponentLimit = 16;
constexpr int kMeasureLimit = 0x10000;
constexpr int kDivisionFlag = 0x8000;
constexpr int kSevenBits = 7;
constexpr int64_t kFar = int64_t{1} << 48;
constexpr int kByteMax = std::numeric_limits<uint8_t>::max();

int kind_of(int code)
{
   return code >> kKindShift;
}

int channel_of(int code)
{
   return code & kChannelMask;
}

size_t value_count(int code)
{
   return kind_of(code) == kProgram || kind_of(code) == kPressure ? 1 : kPairSize;
}

} // namespace

MidiReader::MidiReader(const Bytes& data, int factor) : data_(data)
{
   if (name_at(0) != "MThd")
   {
      throw ManifestError("not a MIDI file");
   }

   position_ = kNameBytes;

   if (number(sizeof(uint32_t)) != kHeaderLength)
   {
      throw ManifestError("the MIDI header's length isn't 6");
   }

   int64_t format = number(sizeof(uint16_t));
   int64_t count = number(sizeof(uint16_t));
   division_ = static_cast<int>(number(sizeof(uint16_t)));

   if (format > 1)
   {
      manifests::refuse("unsupported MIDI format (", format, ")");
   }

   if (division_ == 0 || (division_ & kDivisionFlag) != 0)
   {
      manifests::refuse("unsupported MIDI time division (", division_, ")");
   }

   find_tracks(count);

   if (tracks_.empty())
   {
      throw ManifestError("no tracks");
   }

   sequence_ = read_sequence(factor);
}

int MidiReader::division() const
{
   return division_;
}

const std::vector<size_t>& MidiReader::tracks() const
{
   return tracks_;
}

const MidiEvents& MidiReader::sequence() const
{
   return sequence_;
}

MidiTrack MidiReader::read_track(size_t start, int channel)
{
   MidiTrack track;
   int64_t time = 0;
   position_ = start;
   status_ = 0;

   while (true)
   {
      time += length();
      int code = next_status();

      if (code == kMeta)
      {
         int meta = next();
         skip_counted();

         if (meta == kEndOfTrack)
         {
            track.events.push_back({time, MidiKind::End});
            return track;
         }
      }
      else if (code >= kSystem)
      {
         skip_counted();
      }
      else if (channel_of(code) != channel)
      {
         position_ += value_count(code);
      }
      else if (std::optional<MidiEvent> read = read_event(code, time))
      {
         // A note that starts with velocity 0 stays as a silent mark.
         track.events.push_back(*read);
         track.has_notes |= read->kind == MidiKind::Note && read->second > 0;
      }
   }
}

void MidiReader::find_tracks(int64_t count)
{
   size_t at = kHeaderBytes;

   for (int64_t i = 0; i < count; i++)
   {
      if (name_at(at) != "MTrk")
      {
         throw ManifestError("a track header doesn't start with MTrk");
      }

      position_ = at + kNameBytes;
      auto size = static_cast<size_t>(number(sizeof(uint32_t)));
      tracks_.push_back(position_);
      at = position_ + size;
   }
}

std::optional<MidiEvent> MidiReader::read_event(int code, int64_t time)
{
   switch (kind_of(code))
   {
   case kNoteOn:
   {
      int key = next();
      int velocity = next();

      if (velocity == 0)
      {
         return MidiEvent{time, MidiKind::Silent};
      }

      return MidiEvent{time, MidiKind::Note, key, velocity, note_length(channel_of(code), key)};
   }

   case kControl:
   {
      int controller = next();
      return MidiEvent{time, MidiKind::Controller, 0, controller, next()};
   }

   case kProgram:
      return MidiEvent{time, MidiKind::Program, 0, next()};

   case kBend:
   {
      int fine = next();
      return MidiEvent{time, MidiKind::Bend, 0, fine, next()};
   }

   default:
      position_ += value_count(code);
      return std::nullopt;
   }
}

int64_t MidiReader::note_length(int channel, int key)
{
   size_t back = position_;
   int back_status = status_;
   int64_t ticks = 0;

   while (true)
   {
      ticks += length();
      int code = next_status();

      if (code == kMeta)
      {
         int meta = next();
         skip_counted();

         if (meta == kEndOfTrack)
         {
            throw ManifestError("a note doesn't end");
         }
      }
      else if (code >= kSystem)
      {
         skip_counted();
      }
      else if (channel_of(code) == channel && (kind_of(code) == kNoteOff || kind_of(code) == kNoteOn))
      {
         int ended = next();
         int velocity = next();

         if (ended == key && (kind_of(code) == kNoteOff || velocity == 0))
         {
            break;
         }
      }
      else
      {
         position_ += value_count(code);
      }
   }

   position_ = back;
   status_ = back_status;
   return ticks;
}

MidiEvents MidiReader::read_sequence(int factor)
{
   MidiEvents events;
   int64_t time = 0;
   position_ = tracks_[0];
   status_ = 0;

   while (true)
   {
      time += length();
      int code = next_status();

      if (code < kSystem)
      {
         position_ += value_count(code);
      }
      else if (code != kMeta)
      {
         skip_counted();
      }
      else if (std::optional<MidiEvent> read = read_meta(time, factor))
      {
         events.push_back(*read);

         if (read->kind == MidiKind::End)
         {
            return events;
         }
      }
   }
}

std::optional<MidiEvent> MidiReader::read_meta(int64_t time, int factor)
{
   int meta = next();
   auto size = static_cast<size_t>(length());

   if (meta >= kTextFirst && meta <= kTextLast)
   {
      return read_marker(time, size);
   }

   switch (meta)
   {
   case kEndOfTrack:
      return MidiEvent{time, MidiKind::End};

   case kTempo:
      if (size != kTempoBytes)
      {
         throw ManifestError("invalid tempo size");
      }

      return MidiEvent{time, MidiKind::Tempo, 0, 0, number(kTempoBytes)};

   case kTimeSignature:
      return read_time_signature(time, size, factor);

   default:
      position_ += size;
      return std::nullopt;
   }
}

std::optional<MidiEvent> MidiReader::read_marker(int64_t time, size_t size)
{
   static const std::map<std::string, MidiKind> kMarkers = {
      {"[", MidiKind::LoopBegin}, {"][", MidiKind::LoopEndBegin}, {"]", MidiKind::LoopEnd}, {":", MidiKind::Label},
   };

   if (size == 0)
   {
      throw ManifestError("failed to read event text");
   }

   std::string text;

   for (size_t at = position_; size <= kMarkerLength && at < std::min(position_ + size, data_.size()); at++)
   {
      text += static_cast<char>(data_[at]);
   }

   position_ += size;
   auto marker = kMarkers.find(text);

   if (marker == kMarkers.end())
   {
      return std::nullopt;
   }

   return MidiEvent{time, marker->second, 0, blocks_++ & kByteMax};
}

MidiEvent MidiReader::read_time_signature(int64_t time, size_t size, int factor)
{
   if (size != kTimeSignatureBytes)
   {
      throw ManifestError("invalid time signature size");
   }

   int beats = next();
   int exponent = next();

   if (exponent >= kExponentLimit)
   {
      throw ManifestError("invalid time signature denominator");
   }

   // The clicks of a metronome and the notes per quarter are not used.
   constexpr size_t kUnused = kTimeSignatureBytes - 2;
   position_ += kUnused;
   int measure = kWholeNote * beats * factor / (1 << exponent);

   if (measure <= 0 || measure >= kMeasureLimit)
   {
      throw ManifestError("invalid time signature");
   }

   return {time, MidiKind::TimeSignature, 0, 0, measure};
}

std::string MidiReader::name_at(size_t at) const
{
   if (at + kNameBytes > data_.size())
   {
      return "";
   }

   auto start = data_.begin() + static_cast<std::ptrdiff_t>(at);
   return {start, start + kNameBytes};
}

int MidiReader::next()
{
   if (position_ >= data_.size())
   {
      throw ManifestError("unexpected end of file");
   }

   return data_[position_++];
}

int64_t MidiReader::number(size_t size)
{
   int64_t value = 0;

   // The highest byte comes first.
   for (size_t i = 0; i < size; i++)
   {
      value = value << bytes::kBitsPerByte | next();
   }

   return value;
}

int64_t MidiReader::length()
{
   int64_t value = 0;

   while (true)
   {
      int read = next();
      value = std::min(value << kSevenBits | (read & (kStatus - 1)), kFar);

      if (read < kStatus)
      {
         return value;
      }
   }
}

void MidiReader::skip_counted()
{
   // Not in one step: that would add to the place before the length was read.
   int64_t count = length();
   position_ += static_cast<size_t>(count);
}

int MidiReader::next_status()
{
   int read = next();

   if (read < kStatus)
   {
      position_--;
      read = status_;
   }

   if (read < kStatus)
   {
      throw ManifestError("invalid event (a data byte without running status)");
   }

   status_ = read < kSystem ? read : 0;
   return read;
}

} // namespace jasper::audio::midi
