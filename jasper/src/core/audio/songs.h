/// @file
/// Songs: their bytes, importing MIDI files, changing fields. Refusals are DocumentErrors.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "compilers/audio/midi/midi_song.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio
{

/// What a track of an imported song plays.
struct TrackReport
{
   std::optional<midi::MidiSong::Source> source;   ///< The MIDI track and channel.
   int steps;                                      ///< Its commands.
   int notes;
   std::optional<int64_t> end_tick;
   std::optional<int64_t> loop_tick;
   int before_program;                             ///< Notes before its first instrument.
};

/// What an import made.
struct MidiReport
{
   std::vector<TrackReport> tracks;
   std::optional<int> frames;   ///< The frame it ends on, or nothing when it loops.
   int size;                    ///< Its bytes.

   static MidiReport of(const midi::MidiSong& song);

   /// It in words, a line each.
   std::vector<std::string> lines() const;

   /// What every track of a song plays, a command a line.
   static std::string listing(const midi::MidiSong& song);
};

/// How an imported song is kept.
namespace forms
{

inline constexpr const char* kMidi = "midi";           ///< As the MIDI file.
inline constexpr const char* kCompiled = "compiled";   ///< As the song made from it.

} // namespace forms

/// What an import of a MIDI file adds.
struct MidiImport
{
   std::string name;                          ///< The song's.
   std::string options = {};                  ///< As a command line has them.
   json::Object fields = {};                  ///< Options as a manifest has them; they come after the text.
   std::string form = forms::kMidi;
   std::optional<std::string> player = {};    ///< The player of a new sound, or nothing for none.
   std::optional<std::string> sound = {};     ///< The name of the new sound.
   bool replace = false;                      ///< Whether it may take the place of a song with that name.
};

/// What importing added.
struct ImportedSong
{
   json::Object entry;
   std::optional<int> sound;   ///< The number of the new sound.
};

namespace songs
{

/// The bytes of a song, whatever it is made from.
AssembledSong code(const Document& document, const std::string& key);

/// Reads options.
/// @param text    as a command line has them
/// @param fields  as a manifest has them
midi::MidiOptions options(const std::string& text, const json::Object& fields = {});

/// Makes a song of a MIDI file.
midi::MidiSong convert_midi(const Bytes& data, const midi::MidiOptions& options, const std::string& name = "song");

ImportedSong import_midi(Document& document, const std::filesystem::path& path, const MidiImport& given);

/// Sets a field of a song's header.
void set_field(Document& document, const std::string& key, const std::string& name, const json::Value& value);

} // namespace songs

} // namespace jasper::audio
