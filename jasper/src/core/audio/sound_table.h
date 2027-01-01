/// @file
/// The sounds a game plays by number, the players and the mixer. Refusals are DocumentErrors.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio
{

/// A name that may be missing.
using MaybeName = std::optional<std::string>;

/// A sound of the table.
struct SoundRow
{
   int number;
   MaybeName song;         ///< Nothing for silence.
   std::string player;     ///< The player it plays on.
   int player_index;       ///< The player's number, or -1.
   MaybeName name;
   int64_t priority;       ///< Its song's.
   bool start_check;       ///< Whether its player refuses a song of a lower priority.
};

/// Changes of a player; what is missing stays.
struct PlayerChange
{
   MaybeName name = {};
   std::optional<int> tracks = {};
   std::optional<bool> start_check = {};
};

namespace sound_table
{

std::vector<const json::Object*> players(const Document& document);
std::vector<SoundRow> sounds(const Document& document);

/// The number of a sound given by number, name or song.
int find(const Document& document, const std::string& text);

void set_song(Document& document, int number, const MaybeName& song);
void set_player_of(Document& document, int number, const std::string& player);

/// Gives a sound another name, or none. An empty one changes nothing.
void set_name(Document& document, int number, const MaybeName& name);

/// Gives a sound another song, player and name at once.
void set(Document& document, int number, const MaybeName& song, const std::string& player, const MaybeName& name);

/// Adds a sound.
/// @return its number
int add(Document& document, const MaybeName& song, const std::string& player, const MaybeName& name = std::nullopt);

/// Removes the last sound; another one is refused.
void remove(Document& document, int number);

/// Changes a player; sounds follow a new name.
void set_player(Document& document, int index, const PlayerChange& change);

/// Adds a player.
/// @return its number
int add_player(Document& document, const std::string& name, int tracks, bool start_check);

/// Tracks of all players, the clip players' included.
int64_t track_total(const Document& document);

/// Changes a setting of the mixer.
void set_mixer(Document& document, const std::string& name, const json::Value& value);

/// An entry of the table.
json::Object row(const MaybeName& song, const std::string& player, const MaybeName& name);

/// How many sounds there are.
int count(const Document& document);

} // namespace sound_table

} // namespace jasper::audio
