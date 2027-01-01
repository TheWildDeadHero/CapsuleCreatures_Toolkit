/// @file
/// Builds the open game with the engine and starts it: the buttons, the Build menu and the log.
#pragma once

#include <deque>
#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "builds/build_plan.h"
#include "builds/build_target.h"
#include "pages/studio_page.h"
#include "panels/panel.h"
#include "programs/programs.h"
#include "settings/user_settings.h"

namespace jasper
{

class BuildPanel : public Panel
{
public:
   /// Gives the open game's project manifest, or nothing.
   using GameFinder = std::function<std::optional<std::filesystem::path>()>;

   /// @param settings        what is remembered for the user; it must outlive the panel
   /// @param game            gives the open game
   /// @param save_all        saves every document; throws a StudioError when one can't be saved
   /// @param shipped_engine  the engine folder that comes with the program (empty: none)
   BuildPanel(UserSettings& settings, GameFinder game, std::function<void()> save_all,
              std::filesystem::path shipped_engine);

   /// Whether the log is shown.
   bool is_shown() const;

   /// Whether a build or the game it started runs.
   bool is_busy() const;

   /// The log's lines.
   const std::deque<std::string>& lines() const;

   /// The log.
   Node view() override;

   /// The buttons over the page.
   Node buttons();
   PageMenu menu();

   void build();
   void build_and_debug();

   /// Ends the build, or the game it started.
   void stop_build();

private:
   using Plan = builds::BuildPlan;
   using Target = builds::BuildTarget;

   bool can_build() const;

   /// @name What is built, by the targets' ids
   ///@{
   std::string build_choice() const;
   std::string debug_choice() const;
   bool builds_debug() const;
   std::vector<MenuEntry> build_choices();
   std::vector<MenuEntry> debug_choices();
   MenuEntry emulator_menu(const Target& target);
   MenuEntry log_entry();
   ///@}

   std::string key_of(const std::string& name) const;
   std::string recall(const std::string& name, const std::vector<std::string>& known) const;
   void remember(const std::string& name, const std::string& value);

   void start(const std::string& action, const std::vector<Target>& targets, bool is_debug, bool runs);
   void report_missing(const Plan& missing);
   void next_plan();
   void next_step();
   void start_game();
   void run(const builds::BuildStep& wanted, bool is_game);

   /// Takes what the program printed, and goes on when it has ended.
   void look();
   void look_later();
   void end_program();
   void fail(const std::string& why);
   void finish();

   void show_log(bool is_on);
   void add(const std::string& line);

   /// Adds what the program printed.
   /// @return whether there was something
   bool add_printed();

   UserSettings& settings_;
   GameFinder game_;
   std::function<void()> save_all_;
   std::filesystem::path shipped_engine_;
   std::filesystem::path engine_;   ///< The one the running build uses.

   std::deque<std::string> lines_;
   int lines_added_ = 0;
   bool is_shown_ = false;
   std::string state_ = "Nothing has been built yet";

   std::deque<Plan> plans_;
   std::deque<builds::BuildStep> steps_;
   std::vector<std::string> failed_;   ///< The targets that were not built.
   std::optional<Plan> plan_;
   std::string step_;                  ///< What the running program does.
   std::unique_ptr<RunningProgram> program_;
   SingleWait looking_;
   bool starts_game_ = false;
   bool is_game_ = false;              ///< Whether the program is the game itself.
};

} // namespace jasper
