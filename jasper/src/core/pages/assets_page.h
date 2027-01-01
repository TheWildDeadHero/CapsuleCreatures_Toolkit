/// @file
/// The page of a game's asset manifest: sprites, texts, fonts, screens and the files the manifest reads.
#pragma once

#include <memory>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/asset_session.h"
#include "pages/studio_page.h"
#include "settings/user_settings.h"

namespace jasper
{

class AssetsPage : public StudioPage
{
public:
   /// Shows a file that was to be opened and is something else; may be empty.
   std::function<void(const std::filesystem::path& path, const std::string& what)> on_other_file;

   /// @name The ids of its tabs
   ///@{
   static constexpr const char* kSprites = "animation";
   static constexpr const char* kScripts = "anim_script";
   static constexpr const char* kAffine = "anim_affine";
   static constexpr const char* kScanline = "anim_scanline";
   static constexpr const char* kScenes = "anim_scene";
   static constexpr const char* kExtensions = "vm_ext";
   static constexpr const char* kDoors = "doors";
   static constexpr const char* kTexts = "text";
   static constexpr const char* kCredits = "credits";
   static constexpr const char* kTables = "text_tables";
   static constexpr const char* kFonts = "fonts";
   static constexpr const char* kBoxes = "text_boxes";
   static constexpr const char* kMenus = "menu_styles";
   static constexpr const char* kGraphics = "screen_graphics";
   static constexpr const char* kPlans = "screen_plans";
   static constexpr const char* kManifest = "manifest";
   ///@}

   /// The key of the label that tells whether the assets compile.
   static constexpr const char* kSummary = "summary";

   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   /// @param settings        what is remembered of the user's choices; they must outlive the page
   explicit AssetsPage(UserSettings& settings, const std::filesystem::path& shipped_engine = {});
   ~AssetsPage() override;

   /// The open manifest with its files, or null.
   AssetSession* session() const;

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
   std::string front_tab() const override;
   void bring_front(const std::string& id) override;
   std::optional<std::string> undo_label() const override;
   std::optional<std::string> redo_label() const override;
   void appear() override;
   void leave() override;

protected:
   void open_file(const std::filesystem::path& path) override;
   void close_file() override;

private:
   struct Tab
   {
      std::string id;
      std::string title;
      std::unique_ptr<AssetPanel> panel;
   };

   void add_tab(const std::string& id, const std::string& title, std::unique_ptr<AssetPanel> panel);

   /// The panel in front, or null while no manifest is open.
   AssetPanel* panel() const;

   /// The document Undo and Redo work on, or null.
   Document* current_document() const;

   /// A document changed: the panel in front follows, and the assets are checked again.
   void documents_changed();

   /// Checks the assets a little at a time.
   void check();
   void go_on_checking();

   void ask_new_file();
   void ask_file();
   void ask_save_as();

   /// Asks about unsaved changes first, then goes on.
   void settle_changes(std::function<void()> then);

   /// Writes the manifest under another name with its images, and goes on with that file.
   void save_as(const std::filesystem::path& path);

   UserSettings& settings_;
   std::filesystem::path shipped_engine_;

   // The panels look at the session, so they come after it and go before it.
   std::unique_ptr<AssetSession> session_;
   std::vector<Tab> tabs_;
   std::string tab_ = kSprites;
   std::string summary_;
   std::shared_ptr<WaitingWork> checking_;
};

} // namespace jasper
