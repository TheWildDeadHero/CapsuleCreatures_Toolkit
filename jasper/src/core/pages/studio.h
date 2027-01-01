/// @file
/// The Studio without its window: the open game and its pages.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "pages/build_panel.h"
#include "pages/game_commands.h"
#include "pages/project_manifest.h"
#include "pages/recorder.h"
#include "pages/studio_page.h"
#include "pages/world_page.h"
#include "settings/user_settings.h"

namespace jasper
{

class BattlePage;
class ProjectPage;

class Studio
{
public:
   /// @param host  the window the pages ask, which must outlive the Studio; null: nothing is asked
   /// @param program   what comes with the program
   /// @param settings  the file the user's choices are remembered in (empty: they are not)
   explicit Studio(PanelHost* host, const ProgramFiles& program = {},
                   const std::filesystem::path& settings = {});

   std::function<void()> on_change;                     ///< Called when anything the window shows may have changed.
   std::function<void(const std::string&)> on_status;   ///< Called with a line for the status bar.

   /// Building the open game and starting it.
   BuildPanel& build();

   /// Opening and making games.
   GameCommands& games();

   /// The open game's plugins.
   GamePlugins& plugins();

   /// Measures the program while the user works; the window tells it how long the pages take.
   Recorder& recorder();

   /// What the program remembers.
   UserSettings& settings();

   /// The menu about the program itself.
   PageMenu help_menu();

   WorldPage& world() const;
   const std::vector<std::unique_ptr<StudioPage>>& pages() const;

   /// The page in front.
   StudioPage& page() const;

   /// The opened file, or nothing.
   const std::optional<std::filesystem::path>& file() const;

   /// What is open, in a word for titles: the game's folder, or the world's file. Empty without.
   std::string name() const;

   /// Whether the opened file is a game, not a world alone.
   bool has_game() const;

   /// Whether a page has unsaved changes.
   bool dirty() const;

   /// Brings a page to the front.
   void show_page(const std::string& id);

   /// Says whether pages are shown beside each other. Then a page goes on playing when another comes to the front.
   void show_pages_beside(bool is_beside);

   /// How many times something was opened: what showed the pages before is out of date once it grows.
   int openings() const;

   /// Opens a game (reference/project.json), or a world alone. Unsaved changes are lost: ask first. When nothing opens,
   /// this throws; a file that is no game leaves the open one as it is.
   /// @return what of the game did not open
   std::vector<std::string> open(const std::filesystem::path& path);

   /// Saves every page's changes.
   void save_all();

private:
   void changed() const;

   /// What is open, for the report.
   std::vector<std::string> recorder_notes() const;
   std::unique_ptr<BattlePage> make_battle_page(const std::filesystem::path& engine);
   std::unique_ptr<ProjectPage> make_project_page(const std::filesystem::path& engine);

   /// Shows what a panel says and does.
   void connect(Panel& panel, PanelHost* host) const;

   std::filesystem::path settings_folder_;
   UserSettings settings_;
   GameCommands games_;
   BuildPanel build_;

   // The pages look at it, so it goes after them.
   GamePlugins plugins_;
   Recorder recorder_;
   std::vector<std::unique_ptr<StudioPage>> pages_;
   WorldPage* world_;
   StudioPage* page_;
   std::optional<std::filesystem::path> file_;
   bool has_game_ = false;
   bool is_beside_ = false;
   int openings_ = 0;
};

} // namespace jasper
