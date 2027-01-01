/// @file
/// Shows the samples, plays them and imports sound files.
#pragma once

#include <optional>
#include <string>
#include <utility>

#include "audio/samples.h"
#include "audio_panels/audio_panel.h"
#include "audio_panels/song_pictures.h"

namespace jasper
{

class SamplePanel : public AudioPanel
{
public:
   explicit SamplePanel(AudioPage& page);

   /// Renders and plays the sample.
   const RenderBar& bar() const;

   /// What the import said last.
   const std::string& message() const;

   /// The chosen sample, or nothing.
   std::optional<std::string> current() const;

   /// Shows a sample.
   void select(const std::string& sample);

   void manifest_opened() override;

private:
   /// What is asked about a file to import.
   struct Import
   {
      std::string path;
      std::string name;
      std::string format = audio::rules::kPlain;
      int lookahead = 1;
      bool pads = true;
      int loop_start = 0;
      bool uses_loop = false;
      int length = 1;
      bool uses_length = false;
      int key = audio::rules::kDefaultKey;
      bool uses_key = false;
      double tune = 0;
      bool uses_tune = false;
      bool replaces = false;

      audio::WavOptions options() const;
   };

   Node content() override;
   Node entry_fields(const std::optional<std::string>& sample, const json::Object& entry);
   std::string description(const std::optional<std::string>& sample, const json::Object& entry) const;
   void draw(const std::optional<std::string>& sample, const json::Object& entry);
   void play();

   Node import_form();
   void tell_import(const std::string& text);
   void browse();
   void convert();
   void import();

   WavePicture wave_;
   RenderBar bar_;
   std::optional<std::string> chosen_;
   std::optional<std::pair<std::string, int>> drawn_for_;
   int play_key_ = audio::rules::kDefaultKey;
   Import import_;
   std::string message_ = "Convert to preview the sample before it is added";
};

} // namespace jasper
