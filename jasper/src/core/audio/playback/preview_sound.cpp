/// @file
/// See preview_sound.h.
#include "audio/playback/preview_sound.h"

#include <algorithm>

#include "collections.h"
#include "compilers/audio/song_format.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

/// The instrument set a tried voice gets.
constexpr const char* kNoteSet = "instruments:studio_note_preview";
constexpr int kNoteVolume = 127;

std::string first_player(const Document& document)
{
   std::vector<const json::Object*> players = sound_table::players(document);

   if (players.empty())
   {
      throw DocumentError("the manifest has no players");
   }

   return json::words(players.front()->get("name"));
}

/// The player the table plays a song on, else the first one.
std::string player_of(const Document& document, const std::string& key)
{
   for (const SoundRow& row : sound_table::sounds(document))
   {
      if (row.song == key && row.player_index >= 0)
      {
         return row.player;
      }
   }

   return first_player(document);
}

} // namespace

std::string PreviewSound::label() const
{
   std::vector<std::string> silent = mapped(muted, [](int track) { return to_text(track); });
   return message(song.value_or("the empty song"), " on ", player,
                  silent.empty() ? "" : message(", tracks [", join(silent, ", "), "] muted"));
}

PreviewSound PreviewSound::of_song(const Document& document, const std::string& key, const MaybeName& player,
                                   const std::set<int>& muted)
{
   return {.song = key, .player = player ? *player : player_of(document, key), .muted = muted};
}

PreviewSound PreviewSound::of_sound(const Document& document, int number)
{
   std::vector<SoundRow> rows = sound_table::sounds(document);

   if (number < 0 || number >= count_of(rows))
   {
      throw DocumentError(message("sound ", number, ": the table has ", count_of(rows), " entries"));
   }

   return {.song = at(rows, number).song, .player = at(rows, number).player};
}

PreviewNote PreviewNote::of(const Document& document, const json::Object& voice, int key, int held,
                            const MaybeName& player)
{
   std::string listing = message("TRACK\nPROGRAM 0\nVOLUME ", kNoteVolume, "\nNOTE 0 ", key, " v", kNoteVolume, "\n");
   const std::vector<int>& lengths = song_format::lengths();

   for (int left = std::max(held, 1); left > 0;)
   {
      int step = *std::prev(std::ranges::upper_bound(lengths, left));
      listing += message("WAIT ", step, "\n");
      left -= step;
   }

   PreviewNote note;

   try
   {
      note.sound.code = assemble(listing + "NOTE_OFF\nEND\n", "note preview");
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }

   note.sound.player = player ? *player : first_player(document);
   note.sound.song = message("song:", voice.text_or("kind", ""), "_note_", song_format::key_name(key));
   note.sound.instruments = kNoteSet;
   note.instruments = {{"key", kNoteSet}, {"voices", json::Array{voice}}};
   return note;
}

} // namespace jasper::audio
