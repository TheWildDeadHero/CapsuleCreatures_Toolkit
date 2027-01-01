/// @file
/// Reads the tracks of a MIDI file.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "bytes.h"
#include "compilers/audio/midi/midi_event.h"

namespace jasper::audio::midi
{

/// Channels of a file.
inline constexpr int kChannels = 16;

/// The events of one channel of a track.
struct MidiTrack
{
   MidiEvents events;
   bool has_notes = false;
};

/// Every problem of a file is a ManifestError.
class MidiReader
{
public:
   /// Reads a file's header and the tempo, measures and markers of its first track.
   /// @param data    the file; must outlive this
   /// @param factor  how much finer ticks are
   MidiReader(const Bytes& data, int factor);

   /// Ticks of the file per quarter note.
   int division() const;

   /// Where each track starts.
   const std::vector<size_t>& tracks() const;

   /// The tempo, measures and markers.
   const MidiEvents& sequence() const;

   /// The events of one channel of the track that starts at a place.
   MidiTrack read_track(size_t start, int channel);

private:
   void find_tracks(int64_t count);
   std::optional<MidiEvent> read_event(int code, int64_t time);
   int64_t note_length(int channel, int key);
   MidiEvents read_sequence(int factor);
   std::optional<MidiEvent> read_meta(int64_t time, int factor);
   std::optional<MidiEvent> read_marker(int64_t time, size_t size);
   MidiEvent read_time_signature(int64_t time, size_t size, int factor);

   std::string name_at(size_t at) const;
   int next();
   int64_t number(size_t size);

   /// A number of 7 bits per byte. One beyond every file's size stays there.
   int64_t length();

   /// Passes the bytes a length before them counts.
   void skip_counted();

   int next_status();

   const Bytes& data_;
   size_t position_ = 0;
   int status_ = 0;
   int blocks_ = 0;
   int division_ = 0;
   std::vector<size_t> tracks_;
   MidiEvents sequence_;
};

} // namespace jasper::audio::midi
