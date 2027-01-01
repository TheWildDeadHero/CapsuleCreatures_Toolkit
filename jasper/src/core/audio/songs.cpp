/// @file
/// See songs.h.
#include "audio/songs.h"

#include "audio/audio_entries.h"
#include "audio/song_view.h"
#include "audio/sound_table.h"
#include "collections.h"
#include "compilers/assets/asset_input.h"
#include "compilers/audio/audio_manifest.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_walk.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

constexpr const char* kKind = "song";

/// @name Characters of the listing's numbers
///@{
constexpr size_t kTickWidth = 6;
constexpr size_t kPlaceWidth = 5;
///@}

TrackReport report_of(const SongWalk& walk, std::optional<midi::MidiSong::Source> source)
{
   TrackReport report = {source, count_of(walk.steps), 0, walk.end_tick, walk.loop_tick, 0};
   bool has_program = false;

   for (const SongStep& step : walk.steps)
   {
      has_program |= step.command == song_format::kProgram;

      if (song_format::is_note(step.command))
      {
         report.notes++;
         report.before_program += has_program ? 0 : 1;
      }
   }

   return report;
}

json::Object midi_entry(const std::string& key, const std::string& relative, const midi::MidiOptions& options)
{
   return {{"key", key}, {"instruments", options.instruments}, {"priority", options.priority},
           {"reverb", options.reverb ? json::Value(*options.reverb) : json::Value()}, {"midi", relative},
           {"options", options.text()}};
}

} // namespace

MidiReport MidiReport::of(const midi::MidiSong& song)
{
   std::vector<SongWalk> walks;
   MidiReport report = {{}, std::nullopt, count_of(song.song.data)};

   for (size_t i = 0; i < song.song.tracks.size(); i++)
   {
      walks.push_back(SongWalk::follow(song.song.data, song.song.tracks[i]));
      report.tracks.push_back(report_of(walks[i], i < song.sources.size() ? std::optional(song.sources[i])
                                                                         : std::nullopt));
   }

   report.frames = SongWalk::frames_to_end(walks);
   return report;
}

std::vector<std::string> MidiReport::lines() const
{
   std::string end = frames ? message("ends after ", *frames, " frames") : "loops (no end)";
   std::vector<std::string> made = {message(tracks.size(), " tracks, ", size, " bytes, ", end)};

   for (size_t i = 0; i < tracks.size(); i++)
   {
      const TrackReport& track = tracks[i];
      std::string source = track.source
         ? message("MIDI track ", track.source->track, " channel ", track.source->channel) : "-";
      std::string stop = track.end_tick ? message("end tick ", *track.end_tick)
                                        : message("loops at tick ", track.loop_tick ? to_text(*track.loop_tick)
                                                                                    : std::string());
      made.push_back(message("track ", i, ": ", source, ": ", track.notes, " notes, ", track.steps, " commands, ",
                             stop));

      if (track.before_program > 0)
      {
         made.push_back(message("   ", track.before_program, " notes come before the track's first PROGRAM (a ",
                                "program change): they play the track's reset voice, a square with envelope 0/0/0/0 ",
                                "(near silent)"));
      }
   }

   return made;
}

std::string MidiReport::listing(const midi::MidiSong& song)
{
   std::string text;

   for (size_t i = 0; i < song.song.tracks.size(); i++)
   {
      SongWalk walk = SongWalk::follow(song.song.data, song.song.tracks[i]);
      const midi::MidiSong::Source& source = song.sources[i];
      text += message("track ", i, " (MIDI track ", source.track, ", channel ", source.channel, "):\n");

      for (const SongStep& step : walk.steps)
      {
         text += message("   ", padded(step.tick, kTickWidth), " @", padded(step.at, kPlaceWidth, '0'), " ",
                         step_text(step), "\n");
      }

      text += walk.end_tick ? message("   end ", *walk.end_tick, "\n")
                            : message("   loops at ", walk.loop_tick.value_or(0), " to @", walk.loop_to.value_or(0),
                                      "\n");
   }

   return text;
}

namespace songs
{

AssembledSong code(const Document& document, const std::string& key)
{
   json::Object alone = {{"schema", rules::kSchema}, {"songs", json::Array{audio_entries::entry(document, key)}}};
   AudioManifest made = AudioManifest::check(alone, document.path().parent_path(), document.pending_files());
   auto song = made.songs.find(key);

   if (song != made.songs.end())
   {
      return song->second;
   }

   std::vector<std::string> problems = kept(made.problems, [&](const std::string& problem)
   {
      return problem.find(key) != std::string::npos;
   });
   throw DocumentError(problems.empty() ? key + ": cannot be loaded" : join(problems, "; "));
}

midi::MidiOptions options(const std::string& text, const json::Object& fields)
{
   json::Object entry = fields;
   entry.set("options", text);

   try
   {
      return midi::MidiOptions::of(entry);
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

midi::MidiSong convert_midi(const Bytes& data, const midi::MidiOptions& options, const std::string& name)
{
   try
   {
      return midi::convert(data, options, name);
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(message("MIDI: ", e.what()));
   }
}

ImportedSong import_midi(Document& document, const std::filesystem::path& path, const MidiImport& given)
{
   bool keeps_midi = given.form == forms::kMidi;

   if (!keeps_midi && given.form != forms::kCompiled)
   {
      throw DocumentError(message("form must be one of ", forms::kMidi, ", ", forms::kCompiled));
   }

   std::string key = audio_entries::full_key(given.name, kKind);
   bool is_old = given.replace && contains(audio_entries::keys(document, kKind), key);
   std::string relative = is_old ? audio_entries::entry(document, key).text_or(keeps_midi ? "midi" : "data", "") : "";

   if (!is_old)
   {
      audio_entries::new_key(document, key, kKind);
   }

   Bytes source;

   try
   {
      source = read_file(path);
   }
   catch (const FileError& e)
   {
      throw DocumentError(message(path.string(), ": ", asset_input::reason_of(path, e)));
   }

   midi::MidiSong song = convert_midi(source, options(given.options, given.fields), split_once(key, ':').second);

   if (relative.empty())
   {
      relative = audio_entries::unique_file(document, "songs", audio_entries::file_stem(key),
                                            keeps_midi ? ".mid" : ".seq");
   }

   ImportedSong made = {keeps_midi ? midi_entry(key, relative, song.options) : song.entry(relative, key), std::nullopt};

   if (given.player)
   {
      const std::vector<const json::Object*> players = sound_table::players(document);

      if (place_of_first(players, [&](const json::Object* one) { return one->get("name").is(*given.player); }) < 0)
      {
         throw DocumentError(message("no player ", json::repr(*given.player)));
      }

      made.sound = sound_table::count(document);
   }

   audio_entries::edit_with_file(document, message("Import ", path.filename().string(), " as ", key), relative,
                                 keeps_midi ? source : song.song.data, [&](json::Object& data)
   {
      audio_entries::put(data.array_or_new("songs"), key, is_old, made.entry);

      if (given.player)
      {
         data.array_or_new("song_table").add(sound_table::row(key, *given.player, given.sound));
      }
   });
   return made;
}

void set_field(Document& document, const std::string& key, const std::string& name, const json::Value& value)
{
   static const std::vector<std::string> kFields = {"instruments", "priority", "reverb", "options"};

   if (!contains(kFields, name))
   {
      throw DocumentError(name + ": a song's header fields are instruments, priority, reverb (options: MIDI songs)");
   }

   audio_entries::entry(document, key);
   audio_entries::edit(document, message(name, " of ", key), [&](json::Object&)
   {
      json::Object& song = audio_entries::live_entry(document, key);

      if (value.is_null() && name == "options")
      {
         song.remove(name);
      }
      else
      {
         song.set(name, value);
      }
   });
}

} // namespace songs

} // namespace jasper::audio
