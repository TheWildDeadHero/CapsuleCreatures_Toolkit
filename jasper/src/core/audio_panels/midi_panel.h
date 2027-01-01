/// @file
/// Converts a MIDI file, shows and plays the result, and adds it to the manifest.
#pragma once

#include <optional>
#include <string>

#include "audio/song_view.h"
#include "audio/songs.h"
#include "audio_panels/audio_panel.h"
#include "audio_panels/song_pictures.h"

namespace jasper
{

class MidiPanel : public AudioPanel
{
public:
   explicit MidiPanel(AudioPage& page);

   /// Renders and plays the converted song.
   const RenderBar& bar() const;

   /// What happened last.
   const std::string& message() const;

   void manifest_opened() override;

private:
   Node content() override;
   Node option_fields(const std::vector<std::string>& sets);
   Node import_fields();
   Node shown_view();

   /// Keeps an option, then writes the line of options anew.
   template <typename T>
   auto option(T& kept)
   {
      return [this, &kept](const auto& value)
      {
         kept = static_cast<T>(value);
         write_options();
         refresh();
      };
   }

   void write_options();
   void browse();
   bool convert();
   void show_song(std::optional<audio::midi::MidiSong> song, const std::string& report, const std::string& message);
   void preview();
   void advance(std::optional<double> seconds);
   void import();

   NoteRoll roll_;
   RenderBar bar_;
   std::string path_;
   std::string name_;
   std::string options_;
   bool has_options_ = false;   ///< Whether the line of options was written for this manifest.
   std::optional<std::string> written_for_;
   std::optional<std::string> instruments_;
   int volume_ = audio::midi::MidiOptions::kFullVolume;
   int priority_ = 0;
   std::optional<int> reverb_;
   int clocks_ = 0;             ///< 1: notes on finer ticks.
   bool is_exact_ = false;
   bool is_compressed_ = true;
   std::string form_ = audio::forms::kMidi;
   int player_ = 0;             ///< 0: no entry in the song table.
   std::string sound_name_;
   bool replaces_ = false;
   std::optional<audio::midi::MidiSong> song_;
   std::optional<audio::SongView> view_of_song_;
   std::string report_;
   std::string tab_;
   std::string message_ = "Choose a MIDI file and convert it";
};

} // namespace jasper
