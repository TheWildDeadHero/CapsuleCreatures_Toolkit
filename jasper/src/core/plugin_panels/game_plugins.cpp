/// @file
/// See game_plugins.h.
#include "plugin_panels/game_plugins.h"

#include <algorithm>

#include "collections.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Keeps the ids of plugins' tabs apart from those of the page's own.
constexpr const char* kPrefix = "plugin/";

} // namespace

GamePlugins::GamePlugins(std::vector<std::filesystem::path> places, std::filesystem::path shipped_engine) :
   open(std::move(places), std::move(shipped_engine)), checks(open), programs(open)
{
}

PluginTabs::PluginTabs(std::vector<std::string> hosts) : hosts_(std::move(hosts))
{
}

void PluginTabs::set_plugins(GamePlugins* plugins)
{
   plugins_ = plugins;
}

GamePlugins* PluginTabs::plugins() const
{
   return plugins_;
}

bool PluginTabs::is_here(const PluginWindow& window) const
{
   return std::ranges::any_of(window.hosts, [this](const std::string& host) { return contains(hosts_, host); });
}

const PluginWindow* PluginTabs::find(const std::string& id) const
{
   if (plugins_ == nullptr)
   {
      return nullptr;
   }

   const std::vector<PluginWindow>& windows = plugins_->open.added().windows;
   auto found = std::ranges::find_if(windows, [&](const PluginWindow& window)
   {
      return is_here(window) && kPrefix + window.id == id;
   });
   return found != windows.end() ? &*found : nullptr;
}

std::vector<TabsNode::Tab> PluginTabs::tabs() const
{
   if (plugins_ == nullptr)
   {
      return {};
   }

   std::vector<PluginWindow> here = kept(plugins_->open.added().windows,
                                         [this](const PluginWindow& window) { return is_here(window); });
   return mapped(here, [](const PluginWindow& window) { return TabsNode::Tab{kPrefix + window.id, window.title}; });
}

bool PluginTabs::has(const std::string& id) const
{
   return find(id) != nullptr;
}

Node PluginTabs::view(const std::string& id) const
{
   const PluginWindow& window = *find(id);
   return nodes::column({
      nodes::label(window.title, TextStyle::Heading),
      nodes::label(message("This panel belongs to the plugin ", plugins_->open.title_of(window.plugin), ". It opens in "
                           "the Python editor, on the saved game.")),
      nodes::row({nodes::button("Open " + window.title, [this, window] { plugins_->programs.open(window); })}),
      plugins_->programs.log(),
   });
}

} // namespace jasper
