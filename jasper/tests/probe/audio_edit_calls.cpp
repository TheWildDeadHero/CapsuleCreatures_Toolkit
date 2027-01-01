/// @file
/// The audio editor's changes and views, for comparisons with the Python editor's.
#include "audio/audio_entries.h"
#include "audio/envelopes.h"
#include "audio/instruments.h"
#include "audio/samples.h"
#include "audio/song_view.h"
#include "audio/songs.h"
#include "audio/sound_table.h"
#include "audio/voice_fields.h"
#include "audio_values.h"
#include "calls.h"
#include "edit_run.h"
#include "files.h"

namespace jasper::probe
{

using namespace audio;

namespace
{

/// The places of a step's arguments.
enum Place : size_t
{
   kFirst,
   kSecond,
   kThird,
   kFourth,
};

std::filesystem::path file_at(const Document& document, const Arguments& given, size_t index)
{
   return document.path().parent_path() / given.text(index);
}

std::optional<int> number_or_nothing(const json::Value& value)
{
   return value.integer() != nullptr ? std::optional(static_cast<int>(*value.integer())) : std::nullopt;
}

MaybeName text_or_nothing(const json::Object& from, const char* name)
{
   return from.text(name) != nullptr ? MaybeName(*from.text(name)) : std::nullopt;
}

std::set<int> set_of(const Arguments& given, size_t index)
{
   std::vector<int> numbers = given.numbers(index);
   return {numbers.begin(), numbers.end()};
}

json::Value show_song(const AssembledSong& song)
{
   return json::Object{{"data", hex(song.data)}, {"tracks", array_of(song.tracks)}};
}

json::Value show_view(const SongView& view)
{
   json::Array tracks;
   json::Array tempo;
   json::Array places;

   for (const TrackView& track : view.tracks())
   {
      json::Array notes;

      for (const SongNote& note : track.notes)
      {
         notes.add(json::Array{note.tick, note.length, note.key, note.played, note.velocity, note.program,
                               note.is_held, note.at});
      }

      json::Array ends = {or_null(track.end_tick), or_null(track.loop_tick), or_null(track.loop_to),
                          or_null(track.error), track.runs_on};
      tracks.add(json::Object{{"notes", notes}, {"ends", ends}, {"programs", array_of(track.programs)},
                              {"listing", array_of(view.listing(track.index))}});
   }

   for (const TempoChange& change : view.tempo())
   {
      tempo.add(json::Array{change.tick, change.track, change.tempo});
   }

   static constexpr int kPlaces[] = {-1, 0, 5, 77, 9999};

   for (int place : kPlaces)
   {
      places.add(view.frame_of(place));
      places.add(view.tick_at(place));
   }

   return json::Object{{"tracks", tracks}, {"tempo", tempo}, {"frames", array_of(view.tick_frames())},
                       {"length", view.length()}, {"loops", view.loops()}, {"end", or_null(view.end_frame())},
                       {"places", places}};
}

json::Value show_window(Document& document, const Arguments& given)
{
   json::Array voices;

   for (const WindowVoice& one : instruments::window(document, given.text(kFirst), given.number(kSecond)))
   {
      voices.add(json::Array{one.index, one.container, one.position, voice_fields::summary(one.voice)});
   }

   return voices;
}

json::Value show_banks(Document& document, const Arguments&)
{
   json::Array banks;

   for (const BankWindows& bank : instruments::bank_windows(document))
   {
      json::Array windows;
      json::Array shared;

      for (const BankWindows::Window& window : bank.windows)
      {
         windows.add(json::Array{window.set, window.offset});
      }

      for (const Overlap& overlap : instruments::overlaps(bank))
      {
         shared.add(json::Array{overlap.first, overlap.second, overlap.shared});
      }

      banks.add(json::Array{bank.key, bank.length, windows, shared});
   }

   return banks;
}

json::Value show_targets(Document& document, const Arguments& given)
{
   json::Array targets;

   for (const SplitTarget& target : instruments::split_targets(document, *given[kFirst].object()))
   {
      targets.add(json::Array{target.keys.first, target.keys.last, target.keys.value,
                              voice_fields::summary(target.voice)});
   }

   return targets;
}

json::Value show_sounds(Document& document, const Arguments&)
{
   json::Array rows;

   for (const SoundRow& row : sound_table::sounds(document))
   {
      rows.add(json::Array{row.number, or_null(row.song), row.player, row.player_index, or_null(row.name),
                           row.priority, row.start_check});
   }

   return rows;
}

json::Value import_sound(Document& document, const Arguments& given)
{
   const json::Object& asked = *given[kThird].object();
   WavOptions options;
   options.format = asked.text_or("format", options.format);
   options.lookahead = static_cast<int>(asked.integer("lookahead", options.lookahead));
   options.pad = asked.get("pad", options.pad).is_truthy();
   options.loop_start = number_or_nothing(asked.get("loop_start"));
   options.length = number_or_nothing(asked.get("length"));
   options.key = number_or_nothing(asked.get("key"));

   if (const double* tune = asked.get("tune_cents").decimal())
   {
      options.tune_cents = *tune;
   }

   return samples::import_wav(document, file_at(document, given, kFirst), given.text(kSecond), options,
                              given.flag(kFourth));
}

json::Value import_song(Document& document, const Arguments& given)
{
   const json::Object& asked = *given[kSecond].object();
   MidiImport wanted = {.name = *asked.text("name")};
   wanted.options = asked.text_or("options", "");
   wanted.fields = asked.child("fields") != nullptr ? *asked.child("fields") : json::Object();
   wanted.form = asked.text_or("form", wanted.form);
   wanted.player = text_or_nothing(asked, "player");
   wanted.sound = text_or_nothing(asked, "sound_name");
   wanted.replace = asked.get("replace").is_truthy();

   std::filesystem::path path = file_at(document, given, kFirst);
   ImportedSong made = songs::import_midi(document, path, wanted);
   const std::string* file = made.entry.text("midi") != nullptr ? made.entry.text("midi") : made.entry.text("data");
   midi::MidiSong song = songs::convert_midi(read_file(path), songs::options(wanted.options, wanted.fields));
   return json::Array{made.entry, or_null(made.sound), hex(audio_entries::file_bytes(document, *file)),
                      array_of(MidiReport::of(song).lines()), MidiReport::listing(song)};
}

json::Value change_player(Document& document, const Arguments& given)
{
   PlayerChange change = {.name = given.name(kSecond), .tracks = number_or_nothing(given[kThird])};

   if (given[kFourth].flag() != nullptr)
   {
      change.start_check = given.flag(kFourth);
   }

   sound_table::set_player(document, given.number(kFirst), change);
   return {};
}

/// An operation that gives nothing.
template <typename Change>
Operation changing(Change change)
{
   return [change](Document& document, const Arguments& given)
   {
      change(document, given);
      return json::Value();
   };
}

const Operations& operations()
{
   using Given = const Arguments&;
   static const Operations all = {
      {"save", changing([](Document& d, Given) { d.save(); })},
      {"problems", [](Document& d, Given) { return array_of(audio_entries::validate(d)); }},
      {"remove", changing([](Document& d, Given a) { audio_entries::remove(d, a.text(kFirst)); })},
      {"references", [](Document& d, Given a) { return array_of(audio_entries::references(d, a.text(kFirst))); }},
      {"window", show_window},
      {"readers", [](Document& d, Given a)
       {
          return array_of(instruments::sets_reading(d, a.text(kFirst), a.number(kSecond)));
       }},
      {"set_voice", changing([](Document& d, Given a)
       {
          instruments::set_voice(d, a.text(kFirst), a.number(kSecond), *a[kThird].object());
       })},
      {"set_voice_field", changing([](Document& d, Given a)
       {
          instruments::set_voice_field(d, a.text(kFirst), a.number(kSecond), a.text(kThird), a[kFourth]);
       })},
      {"new_voice", [](Document& d, Given a) { return voice_fields::create(d, a.text(kFirst), a[kSecond].object()); }},
      {"add_set", [](Document& d, Given a)
       {
          return instruments::add_set(d, a.text(kFirst), a.name(kSecond), a.number(kThird));
       }},
      {"add_bank", [](Document& d, Given a) { return instruments::add_bank(d, a.text(kFirst)); }},
      {"append_voice", [](Document& d, Given a)
       {
          return instruments::append_voice(d, a.text(kFirst), *a[kSecond].object());
       }},
      {"set_window", changing([](Document& d, Given a)
       {
          instruments::set_window_offset(d, a.text(kFirst), a.number(kSecond));
       })},
      {"bank_windows", show_banks},
      {"add_keymap",
       [](Document& d, Given a) { return instruments::add_keymap(d, a.text(kFirst), a.number(kSecond)); }},
      {"set_keymap_range", changing([](Document& d, Given a)
       {
          instruments::set_keymap_range(d, a.text(kFirst), a.number(kSecond), a.number(kThird), a.number(kFourth));
       })},
      {"split_targets", show_targets},
      {"add_wave", [](Document& d, Given a) { return samples::add_wave(d, a.text(kFirst), a.numbers(kSecond)); }},
      {"import_wav", import_sound},
      {"levels", [](Document& d, Given a)
       {
          return array_of(samples::levels(d, a.text(kFirst), number_or_nothing(a[kSecond])));
       }},
      {"set_sample", changing([](Document& d, Given a)
       {
          samples::set_field(d, a.text(kFirst), a.text(kSecond), a[kThird]);
       })},
      {"import_midi", import_song},
      {"set_song", changing([](Document& d, Given a)
       {
          songs::set_field(d, a.text(kFirst), a.text(kSecond), a[kThird]);
       })},
      {"sounds", show_sounds},
      {"find_sound", [](Document& d, Given a) { return sound_table::find(d, a.text(kFirst)); }},
      {"set_sound_song", changing([](Document& d, Given a)
       {
          sound_table::set_song(d, a.number(kFirst), a.name(kSecond));
       })},
      {"set_sound", changing([](Document& d, Given a)
       {
          sound_table::set(d, a.number(kFirst), a.name(kSecond), a.text(kThird), a.name(kFourth));
       })},
      {"set_sound_player", changing([](Document& d, Given a)
       {
          sound_table::set_player_of(d, a.number(kFirst), a.text(kSecond));
       })},
      {"set_sound_name", changing([](Document& d, Given a)
       {
          sound_table::set_name(d, a.number(kFirst), a.name(kSecond));
       })},
      {"add_sound", [](Document& d, Given a)
       {
          return sound_table::add(d, a.name(kFirst), a.text(kSecond), a.name(kThird));
       }},
      {"remove_sound", changing([](Document& d, Given a) { sound_table::remove(d, a.number(kFirst)); })},
      {"set_player", change_player},
      {"add_player", [](Document& d, Given a)
       {
          return sound_table::add_player(d, a.text(kFirst), a.number(kSecond), a.flag(kThird));
       }},
      {"track_total", [](Document& d, Given) { return sound_table::track_total(d); }},
      {"set_mixer", changing([](Document& d, Given a) { sound_table::set_mixer(d, a.text(kFirst), a[kSecond]); })},
      {"song_view", [](Document& d, Given a) { return show_view(SongView::of(d, a.text(kFirst))); }},
      {"mute", [](Document& d, Given a)
       {
          return show_song(mute(songs::code(d, a.text(kFirst)), set_of(a, kSecond)));
       }},
      {"silent", [](Document&, Given a)
       {
          return array_of(silent_tracks(a.number(kFirst), set_of(a, kSecond), set_of(a, kThird)));
       }},
   };
   return all;
}

} // namespace

json::Value edit_audio(const json::Object& request)
{
   return run_edits(request, operations());
}

json::Value draw_envelope(const json::Object& request)
{
   EnvelopeCurve curve = envelopes::of(*request.child("voice"), static_cast<int>(request.integer("held", 0)));
   return json::Array{array_of(curve.levels), curve.highest};
}

json::Value view_song(const json::Object& request)
{
   return show_view(SongView({unhex(*request.text("data")), numbers_in(*request.array("tracks"))}));
}

} // namespace jasper::probe
