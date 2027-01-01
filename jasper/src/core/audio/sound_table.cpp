/// @file
/// See sound_table.h.
#include "audio/sound_table.h"

#include <algorithm>
#include <functional>
#include <map>

#include "audio/audio_entries.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio::sound_table
{

namespace
{

constexpr const char* kTable = "song_table";
constexpr const char* kPlayers = "players";
constexpr const char* kNameKind = "sound";
constexpr int kDecimal = 10;

MaybeName text_of(const json::Object& entry, const char* field)
{
   const std::string* text = entry.text(field);
   return text != nullptr ? MaybeName(*text) : std::nullopt;
}

json::Value or_null(const MaybeName& name)
{
   return name ? json::Value(*name) : json::Value();
}

void put_name(json::Object& entry, const MaybeName& name)
{
   if (!name)
   {
      entry.remove("name");
   }
   else if (!name->empty())
   {
      entry.set("name", audio_entries::full_key(*name, kNameKind));
   }
}

void change(Document& document, int number, const std::function<void(json::Object& entry)>& change)
{
   int total = count(document);

   if (number < 0 || number >= total)
   {
      throw DocumentError(message("sound ", number, ": the table has ", total, " entries"));
   }

   audio_entries::edit(document, message("Sound ", number), [&](json::Object& data)
   {
      if (json::Object* entry = data.edit_array(kTable)->edit(static_cast<size_t>(number)).edit_object())
      {
         change(*entry);
      }
   });
}

void refuse_taken(const Document& document, const std::string& name)
{
   for (const json::Object* player : players(document))
   {
      if (player->get("name").is(name))
      {
         throw DocumentError(message("a player is called ", json::repr(name), " already"));
      }
   }
}

/// The entry of the player with a number, among those that are objects.
json::Object& live_player(json::Object& data, int index)
{
   json::Array& entries = *data.edit_array(kPlayers);
   size_t at = 0;

   for (int left = index; entries[at].object() == nullptr || left-- > 0; at++)
   {
   }

   return *entries.edit(at).edit_object();
}

} // namespace

std::vector<const json::Object*> players(const Document& document)
{
   return document.data().objects(kPlayers);
}

std::vector<SoundRow> sounds(const Document& document)
{
   std::vector<const json::Object*> all = players(document);
   std::map<std::string, int64_t> priorities;
   std::vector<SoundRow> rows;

   for (const json::Object* song : document.data().objects("songs"))
   {
      priorities[song->text_or("key", "")] = song->integer("priority", 0);
   }

   const json::Array* table = document.data().array(kTable);

   for (int i = 0; i < count(document); i++)
   {
      static const json::Object kNothing;
      const json::Object* given = (*table)[static_cast<size_t>(i)].object();
      const json::Object& entry = given != nullptr ? *given : kNothing;
      MaybeName song = text_of(entry, "song");
      MaybeName named = text_of(entry, "player");
      int player = place_of_first(all, [&](const json::Object* one) { return named && one->get("name").is(*named); });
      auto priority = priorities.find(song.value_or(""));

      rows.push_back({.number = i,
                      .song = song,
                      .player = json::words(entry.get("player")),
                      .player_index = player,
                      .name = text_of(entry, "name"),
                      .priority = priority != priorities.end() ? priority->second : 0,
                      .start_check = player >= 0 && at(all, player)->get("start_check").is_truthy()});
   }

   return rows;
}

int find(const Document& document, const std::string& text)
{
   std::vector<SoundRow> rows = sounds(document);

   if (!text.empty() && text.find_first_not_of("0123456789") == std::string::npos)
   {
      std::optional<int64_t> number = whole_number(text, kDecimal);

      if (!number || *number >= count_of(rows))
      {
         size_t start = std::min(text.find_first_not_of('0'), text.size() - 1);
         throw DocumentError(message("sound ", text.substr(start), ": the table has ", rows.size(), " entries"));
      }

      return static_cast<int>(*number);
   }

   int found = place_of_first(rows, [&](const SoundRow& one) { return one.name == text; });
   found = found >= 0 ? found : place_of_first(rows, [&](const SoundRow& one) { return one.song == text; });

   if (found < 0)
   {
      throw DocumentError(message("no sound ", json::repr(text), " in the song table"));
   }

   return found;
}

void set_song(Document& document, int number, const MaybeName& song)
{
   change(document, number, [&](json::Object& entry) { entry.set("song", or_null(song)); });
}

void set_player_of(Document& document, int number, const std::string& player)
{
   change(document, number, [&](json::Object& entry) { entry.set("player", player); });
}

void set_name(Document& document, int number, const MaybeName& name)
{
   change(document, number, [&](json::Object& entry) { put_name(entry, name); });
}

void set(Document& document, int number, const MaybeName& song, const std::string& player, const MaybeName& name)
{
   change(document, number, [&](json::Object& entry)
   {
      entry.set("song", or_null(song));
      entry.set("player", player);
      put_name(entry, name);
   });
}

int add(Document& document, const MaybeName& song, const std::string& player, const MaybeName& name)
{
   int number = count(document);
   audio_entries::edit(document, message("Add sound ", number), [&](json::Object& data)
   {
      data.array_or_new(kTable).add(row(song, player, name));
   });
   return number;
}

void remove(Document& document, int number)
{
   if (number != count(document) - 1)
   {
      throw DocumentError("only the last sound can be removed (the numbers of the others would change); set an "
                          "entry's song to none to empty it");
   }

   audio_entries::edit(document, message("Remove sound ", number), [&](json::Object& data)
   {
      data.edit_array(kTable)->remove_at(static_cast<size_t>(number));
   });
}

void set_player(Document& document, int index, const PlayerChange& change)
{
   std::vector<const json::Object*> all = players(document);

   if (index < 0 || index >= count_of(all))
   {
      throw DocumentError(message("player ", index, ": there are ", all.size()));
   }

   MaybeName old = text_of(*at(all, index), "name");
   bool is_renamed = change.name && change.name != old;

   if (is_renamed)
   {
      refuse_taken(document, *change.name);
   }

   audio_entries::edit(document, message("Player ", old.value_or("None")), [&](json::Object& data)
   {
      json::Object& player = live_player(data, index);

      if (is_renamed)
      {
         player.set("name", *change.name);
      }

      if (change.tracks)
      {
         player.set("tracks", *change.tracks);
      }

      if (change.start_check)
      {
         player.set("start_check", *change.start_check);
      }

      json::Array* table = is_renamed && old ? data.edit_array(kTable) : nullptr;

      for (size_t i = 0; table != nullptr && i < table->size(); i++)
      {
         json::Object* sound = table->edit(i).edit_object();

         if (sound != nullptr && sound->get("player").is(*old))
         {
            sound->set("player", *change.name);
         }
      }
   });
}

int add_player(Document& document, const std::string& name, int tracks, bool start_check)
{
   int number = count_of(players(document));
   refuse_taken(document, name);
   audio_entries::edit(document, "Add player " + name, [&](json::Object& data)
   {
      data.array_or_new(kPlayers).add(json::Object{{"name", name}, {"tracks", tracks}, {"start_check", start_check}});
   });
   return number;
}

int64_t track_total(const Document& document)
{
   int64_t total = rules::kClipTracks;

   for (const json::Object* player : players(document))
   {
      total += player->integer("tracks", 0);
   }

   return total;
}

void set_mixer(Document& document, const std::string& name, const json::Value& value)
{
   static const std::vector<std::string> kFields = {"rate", "channels", "master_volume", "dac_bits", "output"};

   if (!contains(kFields, name))
   {
      throw DocumentError(message(name, ": the mixer's settings are ", join(kFields, ", ")));
   }

   audio_entries::edit(document, "Mixer " + name, [&](json::Object& data)
   {
      data.child_or_new("mixer").set(name, value);
   });
}

json::Object row(const MaybeName& song, const std::string& player, const MaybeName& name)
{
   json::Object made = {{"song", or_null(song)}, {"player", player}};

   if (name && !name->empty())
   {
      put_name(made, name);
   }

   return made;
}

int count(const Document& document)
{
   const json::Array* table = document.data().array(kTable);
   return table != nullptr ? count_of(*table) : 0;
}

} // namespace jasper::audio::sound_table
