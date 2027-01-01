/// @file
/// The audio compiler and its parts, for comparisons with the engine's tools.
#include "audio_values.h"
#include "calls.h"
#include "compilers/audio/audio_manifest.h"
#include "compilers/audio/audio_source.h"
#include "compilers/audio/dpcm.h"
#include "compilers/audio/midi/midi_song.h"
#include "compilers/audio/sample_converter.h"
#include "compilers/audio/song_decoder.h"
#include "compilers/audio/song_walk.h"

namespace jasper::probe
{

using namespace audio;

namespace
{

json::Value show(const SongWalk& walk)
{
   json::Array steps;

   for (const SongStep& step : walk.steps)
   {
      steps.add(json::Array{step.tick, step.at, step.command, array_of(step.arguments)});
   }

   return json::Object{{"steps", steps}, {"end", or_null(walk.end_tick)}, {"loop", or_null(walk.loop_tick)},
                       {"loop_to", or_null(walk.loop_to)}};
}

} // namespace

json::Value assemble_song(const json::Object& request)
{
   AssembledSong song = assemble(*request.text("text"));
   return json::Object{{"data", hex(song.data)}, {"tracks", array_of(song.tracks)}};
}

json::Value decode_song(const json::Object& request)
{
   AssembledSong song = {unhex(*request.text("data")), numbers_in(*request.array("tracks"))};
   json::Array commands;

   for (const DecodedCommand& one : decode(song.data))
   {
      commands.add(json::Array{one.at, one.size, one.text, or_null(one.target), or_null(one.error)});
   }

   return json::Object{{"commands", commands}, {"text", disassemble(song.data, song.tracks)},
                       {"problems", array_of(check_song(song, "song"))}};
}

json::Value compress_levels(const json::Object& request)
{
   std::vector<int> levels = numbers_in(*request.array("levels"));
   Bytes made = dpcm::encode(levels, static_cast<int>(request.integer("lookahead", 0)),
                             request.get("pad").is_truthy());
   return json::Object{{"data", hex(made)}, {"levels", array_of(dpcm::decode(made, static_cast<int>(levels.size())))}};
}

json::Value convert_sample(const json::Object& request)
{
   ConvertedSample sample = convert_entry(*request.child("entry"), *request.text("folder"));
   return json::Object{{"entry", sample.entry("sample:X", "x.bin")}, {"data", hex(sample.data)},
                       {"header", hex(sample.header())}, {"samples", sample.samples}};
}

json::Value convert_midi(const json::Object& request)
{
   midi::MidiOptions options = midi::MidiOptions::of(*request.child("options"));
   midi::MidiSong made = midi::convert(unhex(*request.text("data")), options);
   std::vector<SongWalk> walks;
   json::Array shown;
   json::Array sources;

   for (int track : made.song.tracks)
   {
      walks.push_back(SongWalk::follow(made.song.data, track));
      shown.add(show(walks.back()));
   }

   for (const midi::MidiSong::Source& source : made.sources)
   {
      sources.add(json::Array{source.track, source.channel});
   }

   return json::Object{{"entry", made.entry("x.seq")}, {"data", hex(made.song.data)}, {"sources", sources},
                       {"walks", shown}, {"frames", or_null(SongWalk::frames_to_end(walks))},
                       {"options", made.options.text()}};
}

json::Value check_audio(const json::Object& request)
{
   AudioManifest made = AudioManifest::check(request.get("manifest"), *request.text("folder"));
   return json::Object{{"problems", array_of(made.problems)}, {"notes", array_of(made.notes)}};
}

json::Value compile_audio(const json::Object& request)
{
   std::filesystem::path path = *request.text("path");
   AudioManifest made = AudioManifest::load(path);
   json::Object usage;

   for (const auto& [category, counts] : audio_usage(made))
   {
      json::Object& names = usage.child_or_new(category);

      for (const auto& [name, count] : counts)
      {
         names.set(name, count);
      }
   }

   std::vector<std::string> files = write_source(made, path.filename().string(),
                                                 static_cast<int>(request.integer("parts", 0)),
                                                 static_cast<int>(request.integer("part_bytes", 0)));
   return json::Object{{"files", array_of(files)}, {"usage", usage}};
}

} // namespace jasper::probe
