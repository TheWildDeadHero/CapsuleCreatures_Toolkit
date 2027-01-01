/// @file
/// See world_page.h.
#include "pages/world_page.h"

#include <algorithm>

#include "editing/encounter_tool.h"
#include "files.h"
#include "games/world_import.h"
#include "pages/import_form.h"
#include "text.h"
#include "tilesets/tileset_panel.h"
#include "world_panels/behaviors_panel.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/encounters_panel.h"
#include "world_panels/events_panel.h"
#include "world_panels/field_panel.h"
#include "world_panels/interactions_panel.h"
#include "world_panels/levels_panel.h"
#include "world_panels/locations_panel.h"
#include "world_panels/modes_panel.h"
#include "world_panels/objects_panel.h"
#include "world_panels/overrides_panel.h"
#include "world_panels/regions_panel.h"
#include "world_panels/world_doors_panel.h"

namespace jasper
{

namespace
{

constexpr const char* kImport = "Import";

} // namespace

WorldPage::WorldPage(const std::filesystem::path& shipped_engine)
   : StudioPage({"studio", "map-editor"}), shipped_engine_(shipped_engine)
{
}

WorldPage::~WorldPage() = default;

MapSession* WorldPage::session() const
{
   return session_.get();
}

World* WorldPage::world() const
{
   return world_.get();
}

const std::string& WorldPage::tab() const
{
   return tab_;
}

std::string WorldPage::id() const
{
   return "world";
}

std::string WorldPage::title() const
{
   return "World";
}

std::string WorldPage::file_key() const
{
   return "maps";
}

std::vector<Panel*> WorldPage::inner_panels()
{
   std::vector<Panel*> panels;

   for (const Tab& tab : tabs_)
   {
      panels.push_back(tab.panel.get());
   }

   return panels;
}

bool WorldPage::dirty() const
{
   return world_ != nullptr && world_->dirty();
}

WorldPanel* WorldPage::panel() const
{
   auto found = std::ranges::find(tabs_, tab_, &Tab::id);
   return found != tabs_.end() ? found->panel.get() : nullptr;
}

Document* WorldPage::map_document() const
{
   return session_ != nullptr && !shows_plugin() ? session_->undo_target() : nullptr;
}

bool WorldPage::shows_plugin() const
{
   return plugin_tabs().has(tab_);
}

std::string WorldPage::front_tab() const
{
   return tab_;
}

void WorldPage::bring_front(const std::string& id)
{
   if (session_ != nullptr && (id == kMap || std::ranges::find(tabs_, id, &Tab::id) != tabs_.end() ||
                               plugin_tabs().has(id)))
   {
      show_tab(id);
   }
}

std::optional<std::string> WorldPage::undo_label() const
{
   if (const WorldPanel* front = panel())
   {
      return front->undo_label();
   }

   Document* document = map_document();
   return document != nullptr ? document->undo_label() : std::nullopt;
}

std::optional<std::string> WorldPage::redo_label() const
{
   if (const WorldPanel* front = panel())
   {
      return front->redo_label();
   }

   Document* document = map_document();
   return document != nullptr ? document->redo_label() : std::nullopt;
}

void WorldPage::undo()
{
   if (WorldPanel* front = panel())
   {
      front->undo();
   }
   else if (session_ != nullptr && !shows_plugin())
   {
      session_->undo();
   }

   refresh();
}

void WorldPage::redo()
{
   if (WorldPanel* front = panel())
   {
      front->redo();
   }
   else if (session_ != nullptr && !shows_plugin())
   {
      session_->redo();
   }

   refresh();
}

void WorldPage::add_tab(const std::string& id, const std::string& title, std::unique_ptr<WorldPanel> panel)
{
   panel->set_host(host());
   panel->on_change = [this] { refresh(); };
   panel->on_edit = [this] { refresh(); };
   panel->on_status = [this](const std::string& line) { say(line); };
   tabs_.push_back({id, title, std::move(panel)});
}

void WorldPage::open_file(const std::filesystem::path& path)
{
   world_ = std::make_unique<World>(path, workspace());
   session_ = std::make_unique<MapSession>(*world_);
   session_->fade_front(is_front_faded_);
   session_->listeners.changed = [this] { refresh(); };
   session_->listeners.pick_changed = [this] { refresh(); };
   session_->listeners.status = [this](const std::string& line) { say(line); };

   EngineFinder engine = engine_of(path);
   scripts_ = std::make_unique<WorldScripts>(*world_, engine);
   event_check_ = std::make_unique<EventCheck>(*world_, *scripts_);
   event_selection_ = {};
   object_selection_ = {};
   override_selection_ = {};
   map_check_ = std::make_unique<MapCheck>(*world_, *scripts_, *event_check_, engine);
   session_->find_problems = [this](const std::string& map) { return problems_of(map); };

   MapSession::Extras extras;
   extras.push_back(std::make_unique<EventTool>(event_selection_));
   extras.push_back(std::make_unique<ObjectTool>(object_selection_));
   extras.push_back(std::make_unique<EncounterTool>());
   extras.push_back(std::make_unique<OverrideTool>(override_selection_));
   session_->set_extras(std::move(extras));

   add_tab(kTileset, "Tileset", std::make_unique<TilesetPanel>(*world_));
   add_tab(kEvents, "Events",
           std::make_unique<EventsPanel>(*world_, *scripts_, event_selection_, *event_check_));
   add_tab(kObjects, "Objects",
           std::make_unique<ObjectsPanel>(*world_, *scripts_, object_selection_, *event_check_));
   auto encounters = std::make_unique<EncountersPanel>(*world_);
   encounters->on_show_map = [this](const std::string& map)
   {
      session_->select_map(map);
      show_tab(kMap);
   };
   add_tab(kEncounters, "Encounters", std::move(encounters));
   add_tab(kLevels, "Levels", std::make_unique<LevelsPanel>(*world_));
   add_tab(kModes, "Movement modes", std::make_unique<ModesPanel>(*world_));
   add_tab(kBehaviors, "Behaviors", std::make_unique<BehaviorsPanel>(*world_));
   add_tab(kDoors, "Doors and draw order", std::make_unique<WorldDoorsPanel>(*world_));
   add_tab(kInteractions, "Interactions", std::make_unique<InteractionsPanel>(*world_, *scripts_));
   add_tab(kField, "Field", std::make_unique<FieldPanel>(*world_));
   add_tab(kLocations, "Locations", std::make_unique<LocationsPanel>(*world_, engine));
   add_tab(kRegions, "Regions", std::make_unique<RegionsPanel>(*world_));
   add_tab(kOverrides, "Override sets",
           std::make_unique<OverridesPanel>(*world_, *scripts_, override_selection_));
   add_tab(kBestiary, "Bestiary", std::make_unique<BestiaryPanel>(*world_, engine, plugins()));
}

std::vector<std::string> WorldPage::problems_of(const std::string& map)
{
   std::vector<std::string> found = map_check_->problems(map);

   if (GamePlugins* asked = plugins())
   {
      for (const PluginNotice& notice : asked->checks.world_notices(world_->file().path(), map))
      {
         found.push_back(message(notice.level, ": ", notice.text));
      }
   }

   return found;
}

EngineFinder WorldPage::engine_of(const std::filesystem::path& file) const
{
   return [file, shipped = shipped_engine_] { return engine_folder::find(file, shipped); };
}

std::vector<PageMenu> WorldPage::menus()
{
   if (world_ == nullptr)
   {
      return {};
   }

   return {{"World", {{"Import from another world...", [this] { import_maps(); }}}}};
}

void WorldPage::import_maps()
{
   Panel::open_file({"Import from world", {"json"}}, [this](const std::filesystem::path& file)
   {
      std::shared_ptr<World> source;

      if (world_ == nullptr || !attempt(kImport, [&] { source = std::make_shared<World>(file); }))
      {
         return;
      }

      auto form = std::make_shared<ImportForm>(*world_, source, "", false);
      show_form(message("Import from ", full_path(file).parent_path().filename().string()), form, "Import",
                [this, form, source, file] { run_import(file, *source, form->choice()); });
   });
}

void WorldPage::run_import(const std::filesystem::path& file, World& source, const game_world::Choice& chosen)
{
   std::vector<std::string> lines;

   if (chosen.maps.empty() && chosen.tilesets.empty())
   {
      say("Nothing was ticked, so nothing is imported");
      return;
   }

   if (!attempt(kImport, [&]
   {
      lines = world_import::run(*world_, source, chosen.maps, chosen.tilesets, engine_of(world_->file().path()));
   }))
   {
      return;
   }

   std::vector<std::string> maps = world_->map_names();

   if (!chosen.maps.empty() && chosen.maps.size() <= maps.size())
   {
      // Imported maps are listed last.
      session_->select_map(maps[maps.size() - chosen.maps.size()]);
   }

   session_->refresh();
   refresh();
   say(message(file.filename().string(), ": ", lines.front(), " (unsaved: Save all writes it)"));

   if (lines.size() > 1)
   {
      tell(kImport, join(lines, "\n"));
   }
}

void WorldPage::close_file()
{
   if (WorldPanel* front = panel())
   {
      front->leave();
   }

   is_front_faded_ = session_ != nullptr ? session_->front_faded() : is_front_faded_;
   tab_ = kMap;
   tabs_.clear();
   session_.reset();
   map_check_.reset();
   event_check_.reset();
   scripts_.reset();
   world_.reset();
}

void WorldPage::save()
{
   if (world_ != nullptr)
   {
      std::vector<std::string> followed = world_->save_all();

      if (!followed.empty())
      {
         say(join(followed, "; "));
      }

      session_->refresh();
      refresh();
   }
}

void WorldPage::show_tab(const std::string& id)
{
   if (WorldPanel* front = panel())
   {
      front->leave();
   }

   tab_ = id;

   if (WorldPanel* front = panel())
   {
      front->appear(session_->map_name());
   }
   else
   {
      // The other tabs may have changed what the maps are made of.
      session_->refresh();
   }

   refresh();
}

Node WorldPage::view()
{
   if (session_ == nullptr)
   {
      return empty_view ? empty_view() : nodes::label("No world is open", TextStyle::Heading);
   }

   std::vector<TabsNode::Tab> shown = {{kMap, "Map"}};

   for (const Tab& tab : tabs_)
   {
      shown.push_back({tab.id, tab.title});
   }

   std::vector<TabsNode::Tab> added = plugin_tabs().tabs();
   shown.insert(shown.end(), added.begin(), added.end());

   // A plugin's tab goes when the plugins are read again.
   if (std::ranges::find(shown, tab_, &TabsNode::Tab::id) == shown.end())
   {
      tab_ = kMap;
   }

   WorldPanel* front = panel();
   Node content = front != nullptr ? nodes::embedded(*front)
                  : shows_plugin() ? plugin_tabs().view(tab_)
                                   : Node{MapEditorNode{session_.get()}};
   return nodes::tabs(std::move(shown), tab_, content.with({.key = tab_, .fills = true}),
                      [this](const std::string& id) { show_tab(id); }).with({.fills = true});
}

} // namespace jasper
