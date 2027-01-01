/// @file
/// The Python programs of the game's plugins that run beside this one, on the saved game: windows, editors and
/// commands. They go on when a page is hidden, as they hold work of their own.
#pragma once

#include <deque>
#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "panels/panel.h"
#include "plugin_panels/open_plugins.h"
#include "programs/programs.h"

namespace jasper
{

class CommandForm;

class PluginPrograms : public Panel
{
public:
   /// @name What they need of the Studio
   ///@{
   std::function<void()> save_all;                         ///< Saves every page's changes; throws StudioError.
   std::function<void(std::function<void()> then)> open_again;   ///< Opens the game again, as it is on the disk now.
   ///@}

   /// @name Keys of the log
   ///@{
   static constexpr const char* kOutput = "plugin output";
   static constexpr const char* kStop = "stop plugins";
   ///@}

   /// @param plugins  the open game's plugins, which must outlive this
   explicit PluginPrograms(OpenPlugins& plugins);

   /// Shows the log alone.
   Node view() override;

   /// What the programs print, with buttons; nothing while none was started.
   std::optional<Node> log();

   /// Opens a plugin's window.
   void open(const PluginWindow& window);

   /// Opens the Python editor of the maps or the bestiary.
   ///@{
   void open_map_editor();
   void open_bestiary_editor();
   ///@}

   /// Asks for a command's arguments and runs it.
   void run(const PluginCommand& command);

private:
   using Times = std::map<std::filesystem::path, std::filesystem::file_time_type>;

   struct Running
   {
      std::string title;
      std::unique_ptr<RunningProgram> program;
   };

   /// Starts one of the Python editor's tools, once the game is saved: the programs read its files.
   void start(const std::string& title, const std::string& tool, const std::vector<std::string>& arguments);
   void start_saved(const std::string& title, const std::string& tool, const std::vector<std::string>& arguments);
   void ask(const PluginCommand& command, std::shared_ptr<CommandForm> form);

   /// Takes what the programs printed; after one ended, shows the files it changed.
   void look();
   void show_changes(const std::string& by);
   void reopen(const std::string& by, size_t changed);
   void stop();
   void add(const std::string& line);

   /// When each open document's file was written last.
   Times times() const;

   OpenPlugins& plugins_;
   std::deque<std::string> lines_;
   int lines_added_ = 0;
   std::vector<Running> running_;
   Times written_;
   SingleWait looking_;
};

} // namespace jasper
