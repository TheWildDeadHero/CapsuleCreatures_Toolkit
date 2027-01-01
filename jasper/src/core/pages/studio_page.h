/// @file
/// A page of the Studio: one part of the open game, such as its worlds or its scripts.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "documents/workspace.h"
#include "panels/panel.h"
#include "plugin_panels/game_plugins.h"

namespace jasper
{

/// A menu a page adds to the window's.
struct PageMenu
{
   std::string title;
   std::vector<MenuEntry> entries;
};

class StudioPage : public Panel
{
public:
   /// @param plugin_hosts  what the plugins whose panels go on the page call it; none when they can't
   explicit StudioPage(std::vector<std::string> plugin_hosts = {});

   /// Its name in the program.
   virtual std::string id() const = 0;

   /// Its name in the page list.
   virtual std::string title() const = 0;

   /// The key of the project manifest that names its file.
   virtual std::string file_key() const = 0;

   /// The files the pages share; one of its own until it is given another.
   const std::shared_ptr<Workspace>& workspace() const;

   /// Gives it the files of the game it opens next.
   void set_workspace(std::shared_ptr<Workspace> workspace);

   /// Gives it the plugins of the open game, which must outlive it.
   void set_plugins(GamePlugins* plugins);

   /// The file it has open, or nothing.
   const std::optional<std::filesystem::path>& file() const;

   /// Opens a file. When that fails the page is closed.
   void open(const std::filesystem::path& path);

   /// Lets go of the file, also of unsaved changes.
   void close();

   virtual bool dirty() const = 0;
   virtual void save() = 0;
   virtual void undo() = 0;
   virtual void redo() = 0;

   /// @name The label of the step undo() would revert or redo() would apply, or nothing
   ///@{
   virtual std::optional<std::string> undo_label() const = 0;
   virtual std::optional<std::string> redo_label() const = 0;
   ///@}

   /// Its own menus.
   virtual std::vector<PageMenu> menus();

   /// The id of its tab or panel in front; empty for a page without.
   virtual std::string front_tab() const;

   /// Brings a tab or panel to the front, if it is there.
   virtual void bring_front(const std::string& id);

   /// Called when the page comes to the front: files of other pages may have changed.
   virtual void appear();

   /// Called when another page comes to the front: what plays stops.
   virtual void leave();

protected:
   /// The tabs the game's plugins add to it.
   const PluginTabs& plugin_tabs() const;

   /// The plugins of the open game, or null in a page alone.
   GamePlugins* plugins() const;

   virtual void open_file(const std::filesystem::path& path) = 0;

   /// Forgets the open file. Called without one too.
   virtual void close_file() = 0;

private:
   std::shared_ptr<Workspace> workspace_ = std::make_shared<Workspace>();
   std::optional<std::filesystem::path> file_;
   PluginTabs plugin_tabs_;
};

} // namespace jasper
