/// @file
/// See project_page.h.
#include "pages/project_page.h"

#include <algorithm>

#include "pages/engine_folder.h"
#include "plugin_panels/plugin_data_panel.h"
#include "plugin_panels/plugins_panel.h"
#include "project_panels/build_memory_panel.h"
#include "project_panels/build_settings_panel.h"
#include "project_panels/build_usage_panel.h"
#include "project_panels/code_page_panel.h"
#include "project_panels/field_frame_panel.h"
#include "worlds/map_format.h"

namespace jasper
{

ProjectPage::ProjectPage(UserSettings& settings, const std::filesystem::path& shipped_engine) :
   StudioPage({"project-settings"}), settings_(settings), shipped_engine_(shipped_engine)
{
}

ProjectPage::~ProjectPage() = default;

Document* ProjectPage::project() const
{
   return project_.get();
}

std::string ProjectPage::id() const
{
   return "project";
}

std::string ProjectPage::title() const
{
   return "Project";
}

std::string ProjectPage::file_key() const
{
   return kFileKey;
}

std::vector<Panel*> ProjectPage::inner_panels()
{
   std::vector<Panel*> panels;
   std::ranges::transform(tabs_, std::back_inserter(panels), [](const Tab& tab) { return tab.panel.get(); });
   return panels;
}

ProjectPanel* ProjectPage::panel() const
{
   auto found = std::ranges::find(tabs_, tab_, &Tab::id);
   return found != tabs_.end() ? found->panel.get() : nullptr;
}

Document* ProjectPage::current_document() const
{
   if (plugin_tabs().has(tab_))
   {
      return nullptr;
   }

   ProjectPanel* front = panel();
   Document* own = front != nullptr ? front->own_document() : nullptr;
   return own != nullptr ? own : project_.get();
}

std::vector<Document*> ProjectPage::documents() const
{
   std::vector<Document*> found;

   if (project_ != nullptr)
   {
      found.push_back(project_.get());
   }

   auto add = [&found](Document* document)
   {
      if (document != nullptr && std::ranges::find(found, document) == found.end())
      {
         found.push_back(document);
      }
   };

   for (const Tab& tab : tabs_)
   {
      if (tab.id != kPluginData)
      {
         add(tab.panel->own_document());
      }
   }

   // Files the plugins' data is in may belong to no page, such as a map that was never shown.
   if (const PluginData* data = plugins() != nullptr && project_ != nullptr ? plugins()->open.data() : nullptr)
   {
      for (const std::shared_ptr<Document>& document : data->documents())
      {
         add(document.get());
      }
   }

   return found;
}

bool ProjectPage::dirty() const
{
   return std::ranges::any_of(documents(), &Document::dirty);
}

void ProjectPage::save()
{
   for (Document* document : documents())
   {
      if (document->dirty())
      {
         document->save();
      }
   }

   refresh();
}

std::optional<std::string> ProjectPage::undo_label() const
{
   Document* document = current_document();
   return document != nullptr ? document->undo_label() : std::nullopt;
}

std::optional<std::string> ProjectPage::redo_label() const
{
   Document* document = current_document();
   return document != nullptr ? document->redo_label() : std::nullopt;
}

void ProjectPage::undo()
{
   if (Document* document = current_document())
   {
      document->undo();
      refresh();
   }
}

void ProjectPage::redo()
{
   if (Document* document = current_document())
   {
      document->redo();
      refresh();
   }
}

std::string ProjectPage::front_tab() const
{
   return tab_;
}

void ProjectPage::bring_front(const std::string& id)
{
   if (std::ranges::any_of(tabs_, [&](const Tab& tab) { return tab.id == id && is_shown(tab); }) ||
       plugin_tabs().has(id))
   {
      show_tab(id);
   }
}

bool ProjectPage::is_shown(const Tab& tab) const
{
   if (tab.id == kPluginData)
   {
      return plugins()->open.has_connector();
   }

   return tab.id != kPlugins || !plugins()->open.plugins().empty() || !plugins()->open.problem().empty();
}

void ProjectPage::appear()
{
   if (ProjectPanel* front = panel())
   {
      front->appear();
   }
}

void ProjectPage::add_tab(const std::string& id, const std::string& title, std::unique_ptr<ProjectPanel> panel)
{
   panel->set_host(host());
   panel->on_change = [this] { refresh(); };
   panel->on_status = [this](const std::string& line) { say(line); };
   tabs_.push_back({id, title, std::move(panel)});
}

void ProjectPage::open_file(const std::filesystem::path& path)
{
   project_ = workspace()->open(path, kProjectSchema);
   folder_ = std::make_unique<BuildFolder>(project_->path(), settings_);

   // Looked for when a tab needs it, as the engine may be put in place while the game is open.
   EngineFinder engine = [path, shipped = shipped_engine_] { return engine_folder::find(path, shipped); };

   add_tab(kSettings, "Build settings", std::make_unique<BuildSettingsPanel>(*project_));
   add_tab(kMemory, "GBA memory", std::make_unique<BuildMemoryPanel>(*project_, *folder_, engine));
   add_tab(kUsage, "Build usage", std::make_unique<BuildUsagePanel>(*project_, *folder_, engine));
   add_tab(kCodePage, "Code page", std::make_unique<CodePagePanel>(*project_, *workspace(), engine));
   add_tab(kField, "Field frame", std::make_unique<FieldFramePanel>(*project_, *workspace(), engine));

   if (plugins() != nullptr)
   {
      add_tab(kPluginData, "Plugin data", std::make_unique<PluginDataPanel>(*project_, *plugins(), [this]
      {
         return shown_map ? shown_map() : std::nullopt;
      }));
      add_tab(kPlugins, "Plugins", std::make_unique<PluginsPanel>(*project_, *plugins(),
                                                                  [this] { show_tab(kPluginData); }));
   }
}

void ProjectPage::close_file()
{
   tab_ = kSettings;
   tabs_.clear();
   folder_.reset();
   project_.reset();
}

void ProjectPage::show_tab(const std::string& id)
{
   tab_ = id;
   appear();
   refresh();
}

Node ProjectPage::view()
{
   if (project_ == nullptr)
   {
      return nodes::column({nodes::label("No game is open", TextStyle::Heading),
                            nodes::label("Open a game (its reference/project.json) with File > Open.")});
   }

   std::vector<TabsNode::Tab> shown;

   for (const Tab& tab : tabs_)
   {
      if (is_shown(tab))
      {
         shown.push_back({tab.id, tab.title});
      }
   }

   std::vector<TabsNode::Tab> added = plugin_tabs().tabs();
   shown.insert(shown.end(), added.begin(), added.end());

   // A plugin's tab goes when the plugins are read again.
   if (std::ranges::find(shown, tab_, &TabsNode::Tab::id) == shown.end())
   {
      tab_ = kSettings;
   }

   ProjectPanel* front = panel();
   Node content = front != nullptr ? nodes::embedded(*front) : plugin_tabs().view(tab_);
   return nodes::tabs(std::move(shown), tab_, content.with({.key = tab_, .fills = true}),
                      [this](const std::string& id) { show_tab(id); }).with({.fills = true});
}

} // namespace jasper
