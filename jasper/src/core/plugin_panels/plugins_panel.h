/// @file
/// The Plugins tab: what each plugin of the game adds, its commands and its windows. Commands and windows are Python
/// code and run as programs beside this one, on the saved game.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "plugin_panels/game_plugins.h"
#include "project_panels/project_panel.h"

namespace jasper
{

class PluginsPanel : public ProjectPanel
{
public:
   static constexpr const char* kList = "plugins";

   /// @param plugins    the open game's plugins, which must outlive the panel
   /// @param show_data  brings the tab with the plugins' data to the front
   PluginsPanel(Document& project, GamePlugins& plugins, std::function<void()> show_data);

   Node view() override;

private:
   static std::string name_of(const GamePlugin& plugin);
   Node details(const GamePlugin& plugin);
   Node window_row(const PluginWindow& window);
   Node command_row(const PluginCommand& command);
   std::optional<Node> extras_view(const std::string& plugin);

   GamePlugins& plugins_;
   std::function<void()> show_data_;
   std::string folder_;   ///< The chosen plugin's folder.
};

} // namespace jasper
