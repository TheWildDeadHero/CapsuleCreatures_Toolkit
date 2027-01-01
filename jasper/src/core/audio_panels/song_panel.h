/// @file
/// Shows the songs, their tracks and commands, and plays them.
#pragma once

#include <memory>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "audio_panels/audio_panel.h"
#include "audio_panels/song_pictures.h"

namespace jasper
{

class SongPanel : public AudioPanel
{
public:
   explicit SongPanel(AudioPage& page);

   /// Renders and plays the song.
   const RenderBar& bar() const;

   /// The chosen song, or nothing.
   std::optional<std::string> current() const;

   /// Shows a song.
   void select(const std::string& key);

   void manifest_opened() override;

private:
   Node content() override;

   /// The songs that pass the filter.
   std::vector<std::string> listed() const;
   void forget_song();
   void read_song(const std::optional<std::string>& key);

   /// The tracks that are not heard.
   std::set<int> silent() const;

   Node header(const std::optional<std::string>& key);
   std::optional<std::string> player_of(const std::optional<std::string>& key) const;
   std::string description(const std::optional<std::string>& key) const;
   Node track_table();
   Node shown_view();
   Node command_view();
   Node tempo_table() const;
   Node state_view();
   Node channel_table(const std::vector<audio::ChannelState>& channels) const;
   void export_text();
   void render();
   void show_render();
   void show_heard(std::shared_ptr<const audio::SoundRender> given);
   void advance(std::optional<double> seconds);
   void pick_tick(int64_t tick);
   void show_frame(int place);

   NoteRoll roll_;
   ChannelLanes lanes_;
   WavePicture wave_;
   RenderBar bar_;
   std::set<int> muted_;
   std::set<int> solo_;
   std::string filter_;
   std::optional<std::string> chosen_;
   std::optional<std::string> player_;

   /// The song and the revision of the manifest that was read last.
   std::optional<std::pair<std::string, int>> made_for_;
   std::optional<audio::SongView> song_;
   std::string error_;
   std::string tab_;
   int command_track_ = 0;   ///< 0: all tracks.
   std::shared_ptr<const audio::SoundRender> heard_;
   std::optional<int> frame_;
};

} // namespace jasper
