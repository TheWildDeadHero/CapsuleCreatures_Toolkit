/// @file
/// A sound of a preview: a song on a player.
#pragma once

#include <cstdint>
#include <optional>
#include <set>
#include <string>

#include "audio/sound_table.h"
#include "compilers/audio/song_assembler.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio
{

struct PreviewSound
{
   /// Ticks a note is held unless told otherwise.
   static constexpr int kNoteTicks = 60;

   MaybeName song;                             ///< The song's key, or nothing for the empty song.
   std::string player;                         ///< The player's name.
   std::set<int> muted = {};                   ///< The tracks that are silent.
   std::optional<AssembledSong> code = {};     ///< The song's bytes if it is none of the manifest's.
   MaybeName instruments = {};                 ///< The instrument set of such a song.
   int64_t priority = 0;                       ///< The priority of such a song.

   /// What the preview plays, for a message.
   std::string label() const;

   /// A song of the manifest on the player it is used with; throws DocumentError when there are no players.
   static PreviewSound of_song(const Document& document, const std::string& key,
                               const MaybeName& player = std::nullopt, const std::set<int>& muted = {});

   /// A sound of the table; throws DocumentError when there is none with that number.
   static PreviewSound of_sound(const Document& document, int number);
};

/// A note of a voice, and the instrument set it needs.
struct PreviewNote
{
   PreviewSound sound;
   json::Object instruments;

   /// Makes one; throws DocumentError when there are no players or the key is none.
   /// @param held    how many ticks it is held
   /// @param player  the player, or nothing for the first one
   static PreviewNote of(const Document& document, const json::Object& voice, int key, int held,
                         const MaybeName& player = std::nullopt);
};

} // namespace jasper::audio
