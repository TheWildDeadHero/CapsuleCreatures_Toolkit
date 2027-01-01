/// @file
/// The World page: the maps of the game, the tilesets they are made of, and what belongs to the world as a whole.
#pragma once

#include <memory>
#include <string>
#include <vector>

#include "editing/event_tool.h"
#include "editing/map_session.h"
#include "editing/object_tool.h"
#include "editing/override_tool.h"
#include "games/game_world.h"
#include "pages/engine_folder.h"
#include "pages/studio_page.h"
#include "world_edits/event_check.h"
#include "world_edits/map_check.h"
#include "world_edits/world_scripts.h"
#include "world_panels/world_panel.h"
#include "worlds/world.h"

namespace jasper
{

class WorldPage : public StudioPage
{
public:
   /// @name The ids of its tabs
   ///@{
   static constexpr const char* kMap = "map";
   static constexpr const char* kTileset = "tileset";
   static constexpr const char* kEvents = "events";
   static constexpr const char* kLevels = "levels";
   static constexpr const char* kModes = "modes";
   static constexpr const char* kBehaviors = "behaviors";
   static constexpr const char* kDoors = "doors";
   static constexpr const char* kInteractions = "interactions";
   static constexpr const char* kLocations = "locations";
   static constexpr const char* kField = "field";
   static constexpr const char* kObjects = "objects";
   static constexpr const char* kEncounters = "encounters";
   static constexpr const char* kRegions = "regions";
   static constexpr const char* kOverrides = "overrides";
   static constexpr const char* kBestiary = "bestiary";
   ///@}

   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   explicit WorldPage(const std::filesystem::path& shipped_engine = {});
   ~WorldPage() override;

   /// Gives what the page shows while no world is open; may be empty.
   std::function<Node()> empty_view;

   /// The map editor's state, or null while no world is open.
   MapSession* session() const;

   /// The open world, or null.
   World* world() const;

   /// The id of the tab in front.
   const std::string& tab() const;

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

protected:
   void open_file(const std::filesystem::path& path) override;
   void close_file() override;

private:
   /// A tab besides the map editor.
   struct Tab
   {
      std::string id;
      std::string title;
      std::unique_ptr<WorldPanel> panel;
   };

   void add_tab(const std::string& id, const std::string& title, std::unique_ptr<WorldPanel> panel);
   void show_tab(const std::string& id);

   /// Asks for another world and what of it to import.
   void import_maps();
   void run_import(const std::filesystem::path& file, World& source, const game_world::Choice& chosen);

   /// Everything worth telling about a map, also what the game's plugins say.
   std::vector<std::string> problems_of(const std::string& map);

   /// Finds the engine of a game's file when a tab needs it, as it may be put in place while the game is open.
   EngineFinder engine_of(const std::filesystem::path& file) const;

   /// Whether a tab of a plugin is in front.
   bool shows_plugin() const;

   /// The panel in front, or null while the map editor or a tab of a plugin is.
   WorldPanel* panel() const;

   /// The document the map editor's Undo works on, or null.
   Document* map_document() const;

   std::filesystem::path shipped_engine_;

   // The session and the panels look at the world, so they come after it and go before it.
   std::unique_ptr<World> world_;
   std::unique_ptr<WorldScripts> scripts_;
   std::unique_ptr<EventCheck> event_check_;
   EventSelection event_selection_;
   ObjectSelection object_selection_;
   OverrideSelection override_selection_;
   std::unique_ptr<MapCheck> map_check_;
   std::unique_ptr<MapSession> session_;
   std::vector<Tab> tabs_;
   std::string tab_ = kMap;

   /// Whether the layers in front are faded; it stays for the next world.
   bool is_front_faded_ = false;
};

} // namespace jasper
