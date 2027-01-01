/// @file
/// The Project page: how the game is built, and what belongs to the game as a whole.
#pragma once

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "documents/document.h"
#include "pages/studio_page.h"
#include "project_panels/build_folder.h"
#include "project_panels/project_panel.h"
#include "settings/user_settings.h"

namespace jasper
{

class ProjectPage : public StudioPage
{
public:
   /// @name The ids of its tabs
   ///@{
   static constexpr const char* kSettings = "settings";
   static constexpr const char* kMemory = "memory";
   static constexpr const char* kUsage = "usage";
   static constexpr const char* kCodePage = "codepage";
   static constexpr const char* kField = "field";
   static constexpr const char* kPluginData = "plugin-data";
   static constexpr const char* kPlugins = "plugins";
   ///@}

   /// The key of the project manifest itself among a game's files.
   static constexpr const char* kFileKey = "project";

   /// @param settings        what is remembered of the user's choices; they must outlive the page
   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   ProjectPage(UserSettings& settings, const std::filesystem::path& shipped_engine);
   ~ProjectPage() override;

   /// Gives the name of the map the World page shows, or nothing; may be empty.
   std::function<std::optional<std::string>()> shown_map;

   /// The open project manifest, or null.
   Document* project() const;

   /// Brings a tab to the front.
   void show_tab(const std::string& id);

   std::string id() const override;
   std::string title() const override;
   std::string file_key() const override;
   Node view() override;
   std::vector<Panel*> inner_panels() override;
   bool dirty() const override;
   void save() override;
   void undo() override;
   void redo() override;
   std::optional<std::string> undo_label() const override;
   std::optional<std::string> redo_label() const override;
   void appear() override;
   std::string front_tab() const override;
   void bring_front(const std::string& id) override;

protected:
   void open_file(const std::filesystem::path& path) override;
   void close_file() override;

private:
   struct Tab
   {
      std::string id;
      std::string title;
      std::unique_ptr<ProjectPanel> panel;
   };

   void add_tab(const std::string& id, const std::string& title, std::unique_ptr<ProjectPanel> panel);

   /// Whether a tab is there: those about plugins only when the game has any.
   bool is_shown(const Tab& tab) const;

   /// The panel in front, or null while no game or a plugin's tab is.
   ProjectPanel* panel() const;

   /// The document Undo and Redo work on, or null.
   Document* current_document() const;

   /// Every open document.
   std::vector<Document*> documents() const;

   UserSettings& settings_;
   std::filesystem::path shipped_engine_;

   // The panels look at the project and the build folder, so they come after them and go before them.
   std::shared_ptr<Document> project_;
   std::unique_ptr<BuildFolder> folder_;
   std::vector<Tab> tabs_;
   std::string tab_ = kSettings;
};

} // namespace jasper
