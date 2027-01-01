/// @file
/// See studio_page.h.
#include "pages/studio_page.h"

#include "files.h"

namespace jasper
{

StudioPage::StudioPage(std::vector<std::string> plugin_hosts) : plugin_tabs_(std::move(plugin_hosts))
{
}

void StudioPage::set_plugins(GamePlugins* plugins)
{
   plugin_tabs_.set_plugins(plugins);
}

const PluginTabs& StudioPage::plugin_tabs() const
{
   return plugin_tabs_;
}

GamePlugins* StudioPage::plugins() const
{
   return plugin_tabs_.plugins();
}

std::string StudioPage::front_tab() const
{
   return "";
}

void StudioPage::bring_front(const std::string&)
{
}

const std::shared_ptr<Workspace>& StudioPage::workspace() const
{
   return workspace_;
}

void StudioPage::set_workspace(std::shared_ptr<Workspace> workspace)
{
   workspace_ = std::move(workspace);
}

const std::optional<std::filesystem::path>& StudioPage::file() const
{
   return file_;
}

void StudioPage::open(const std::filesystem::path& path)
{
   close();
   open_file(path);
   file_ = full_path(path);
   refresh();
}

void StudioPage::close()
{
   file_.reset();
   close_file();
   refresh();
}

std::vector<PageMenu> StudioPage::menus()
{
   return {};
}

void StudioPage::appear()
{
}

void StudioPage::leave()
{
}

} // namespace jasper
