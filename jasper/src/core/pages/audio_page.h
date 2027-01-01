/// @file
/// The page of a game's audio manifest: songs, instruments, samples and sound effects.
#pragma once

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "audio_panels/audio_panel.h"
#include "documents/document.h"
#include "pages/studio_page.h"

namespace jasper
{

class AudioPage : public StudioPage
{
public:
   /// @name The ids of its tabs
   ///@{
   static constexpr const char* kSongs = "songs";
   static constexpr const char* kInstruments = "instruments";
   static constexpr const char* kSamples = "samples";
   static constexpr const char* kMidi = "midi";
   static constexpr const char* kSounds = "sounds";
   ///@}

   AudioPage();
   ~AudioPage() override;

   /// The open manifest, or null.
   Document* document() const;

   /// What is wrong with the manifest.
   const std::vector<std::string>& problems() const;

   /// The id of the tab in front.
   const std::string& tab() const;

   /// Brings a tab to the front.
   void show_tab(const std::string& id);

   std::string id() const override;
   std::string title() const override;
   std::string file_key() const override;
   Node view() override;
   std::vector<Panel*> inner_panels() override;
   std::vector<PageMenu> menus() override;
   bool dirty() const override;
   void save() override;
   void undo() override;
   void redo() override;
   std::optional<std::string> undo_label() const override;
   std::optional<std::string> redo_label() const override;
   void leave() override;

protected:
   void open_file(const std::filesystem::path& path) override;
   void close_file() override;

private:
   AudioPanel& front() const;
   void forget();
   Node problem_list() const;

   /// Checks a copy of the manifest in another thread, when it changed since the last check.
   void check();
   void check_now();

   /// Asks about unsaved changes first, then goes on.
   void settle_changes(std::function<void()> then);
   void ask_new_file();
   void ask_file();
   void ask_save_as();

   /// Writes the manifest under another name with the files it names, and goes on with that one.
   void save_as(const std::filesystem::path& path);
   void show_render_folder();

   std::shared_ptr<Document> document_;
   std::vector<std::unique_ptr<AudioPanel>> panels_;
   std::string tab_ = kSongs;
   std::vector<std::string> problems_;

   /// Counts the checks, so an answer that comes too late is dropped.
   int checks_ = 0;
   std::optional<int> checked_revision_;
};

} // namespace jasper
