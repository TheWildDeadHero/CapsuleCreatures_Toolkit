/// @file
/// Edits the table of sounds, the players and the mixer, and plays sounds, clips and two sounds at once.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "audio/playback/clip_options.h"
#include "audio/playback/sound_pair.h"
#include "audio/sound_table.h"
#include "audio_panels/audio_panel.h"
#include "audio_panels/song_pictures.h"

namespace jasper
{

class SoundPanel : public AudioPanel
{
public:
   explicit SoundPanel(AudioPage& page);

   /// @name Render and play a sound, a clip, and two sounds
   ///@{
   const RenderBar& bar() const;
   const RenderBar& clip_bar() const;
   const RenderBar& pair_bar() const;
   ///@}

   /// Shows a sound.
   void select(int number);

   void manifest_opened() override;

private:
   Node content() override;
   Node shown_view();

   Node table_view();
   Node sound_table_view(const std::vector<audio::SoundRow>& rows);
   Node entry_fields(const std::vector<audio::SoundRow>& rows);

   /// The fields below the table keep what was typed until another sound or change comes.
   void read_entry(const std::vector<audio::SoundRow>& rows);
   audio::MaybeName typed_name() const;
   void apply();
   void add_sound();

   Node player_view(const std::vector<audio::SoundRow>& rows);
   void change_player(int row, const audio::PlayerChange& change);
   void add_player();
   Node mixer_view();
   void play_sound();

   Node clip_view();
   void play_clip();

   Node pair_view();
   int last_sound() const;
   void play_pair();
   void show_pair(std::shared_ptr<const audio::SoundPair> heard);

   ChannelLanes chart_;
   RenderBar bar_;
   RenderBar clip_bar_;
   RenderBar pair_bar_;
   std::string tab_;

   int chosen_ = 0;
   std::optional<std::pair<int, int>> entry_of_;   ///< The sound and the revision the fields were read for.
   audio::MaybeName song_;
   std::string player_;
   std::string name_;
   bool plays_saved_ = false;
   std::string new_player_;

   int clip_ = 0;
   audio::ClipOptions clip_values_;

   int first_ = 0;
   int second_ = 0;
   int delay_ = 1;
   int frames_ = audio::SoundPair::kDefaultFrames;
   std::string outcome_;
};

} // namespace jasper
