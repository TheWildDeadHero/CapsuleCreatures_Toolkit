/// @file
/// The plugins of the open game, for the pages that show what they add.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "panels/node.h"
#include "plugin_panels/open_plugins.h"
#include "plugin_panels/plugin_checks.h"
#include "plugin_panels/plugin_programs.h"

namespace jasper
{

struct GamePlugins
{
   /// @param places          where the Python editor may be besides the engine and the game
   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   GamePlugins(std::vector<std::filesystem::path> places, std::filesystem::path shipped_engine);
   GamePlugins(const GamePlugins&) = delete;
   GamePlugins& operator=(const GamePlugins&) = delete;

   OpenPlugins open;
   PluginChecks checks;
   PluginPrograms programs;
};

/// The tabs the game's plugins add to a page. Their panels are Python code, so each tab opens its panel in a window of
/// the Python editor.
class PluginTabs
{
public:
   /// @param hosts  what the plugins call the page
   explicit PluginTabs(std::vector<std::string> hosts);

   /// Gives it the plugins, which must outlive it; without them it has no tabs.
   void set_plugins(GamePlugins* plugins);
   GamePlugins* plugins() const;

   /// The tabs, once the plugins are read.
   std::vector<TabsNode::Tab> tabs() const;

   /// Whether a tab is one of them.
   bool has(const std::string& id) const;

   /// What a tab shows; only for one of them.
   Node view(const std::string& id) const;

private:
   /// The window of a tab, or null.
   const PluginWindow* find(const std::string& id) const;
   bool is_here(const PluginWindow& window) const;

   std::vector<std::string> hosts_;
   GamePlugins* plugins_ = nullptr;
};

} // namespace jasper
