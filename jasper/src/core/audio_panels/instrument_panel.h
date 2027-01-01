/// @file
/// Edits the instrument sets: their voices, key splits, drum sets and banks.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "audio/instruments.h"
#include "audio_panels/audio_panel.h"
#include "audio_panels/audio_pictures.h"
#include "compilers/audio/audio_rules.h"

namespace jasper
{

namespace audio
{
struct VoiceField;
}

class InstrumentPanel : public AudioPanel
{
public:
   explicit InstrumentPanel(AudioPage& page);

   /// Renders and plays a note.
   const RenderBar& bar() const;

   /// The chosen instrument set, or nothing.
   std::optional<std::string> current_set() const;

   /// Shows a voice of a set.
   void select(const std::optional<std::string>& set, int index);

   void manifest_opened() override;

private:
   static constexpr int kUsualHeld = 30;

   Node content() override;

   std::vector<audio::WindowVoice> window_of(const std::optional<std::string>& set) const;

   /// The bank a set names that is not there, or nothing.
   std::optional<std::string> missing_bank(const std::string& set) const;

   Node set_column(const std::optional<std::string>& set);
   void add_window(const std::optional<std::string>& bank, int offset);
   void add_set(const std::optional<std::string>& bank, int offset);
   void add_bank();

   Node window_column(const std::optional<std::string>& set, const std::vector<audio::WindowVoice>& window);
   void append_voice();

   Node shown_view(const std::optional<std::string>& set, const audio::WindowVoice* place);
   Node voice_view(const std::optional<std::string>& set, const audio::WindowVoice* place);
   Node field(const std::string& set, int index, const json::Object& voice, const audio::VoiceField& wanted);
   void play_note();

   Node split_view(const json::Object* voice);
   void choose_keys(const std::optional<audio_pictures::Keys>& chosen, int value = 0);

   /// A click on a key, or a drag from the last click to it.
   void pick_key(int key, bool is_drag, const std::vector<int>& values);
   void set_keys(const std::string& keymap);

   Node drum_view(const json::Object* voice);
   Node bank_view(const std::optional<std::string>& set) const;

   RenderBar bar_;
   std::optional<std::string> chosen_set_;
   int chosen_index_ = 0;
   std::optional<int> window_offset_;
   std::string new_name_;
   bool shows_padding_ = false;
   std::string new_kind_ = audio::rules::voice_kinds().front();
   std::string tab_;
   int held_ = kUsualHeld;
   int play_key_ = audio::rules::kDefaultKey;
   std::optional<audio_pictures::Keys> keys_;
   int first_key_ = 0;   ///< Where a drag over the keys began.
   int entry_value_ = 0;
};

} // namespace jasper
