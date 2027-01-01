/// @file
/// Makes a song from a MIDI file.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/audio/midi/midi_options.h"
#include "compilers/audio/song_assembler.h"
#include "json/value.h"

namespace jasper::audio::midi
{

/// A song made from a MIDI file.
struct MidiSong
{
   /// The place in the file a track was made from.
   struct Source
   {
      int track;
      int channel;
   };

   std::string name;
   MidiOptions options;
   AssembledSong song;
   std::vector<Source> sources;   ///< Of each track.

   /// The manifest's entry of it.
   /// @param path  the file with its bytes
   /// @param key   its key, or nothing for its name's
   json::Object entry(const std::string& path, const std::optional<std::string>& key = std::nullopt) const;
};

/// Makes a song: a track for each channel of each MIDI track that has notes. Throws ManifestError when the file or an
/// option is wrong.
/// @param name  the song's name unless the options have one
MidiSong convert(const Bytes& data, const MidiOptions& options, const std::string& name = "song");

} // namespace jasper::audio::midi
