/// @file
/// Builds the open game with the engine and starts it: the build controls, the Build menu and the log.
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
#include "builds/build_type.h"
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

   /// The controls over the page: the lists of build types and targets, Start and Stop.
   Node buttons();
   PageMenu menu();

   /// Starts the chosen build type for the chosen target.
   void build();

   /// Chooses Build and test, and starts it.
   void build_and_test();

   /// Ends the build, or the game it started.
   void stop_build();

private:
   using Plan = builds::BuildPlan;
   using Target = builds::BuildTarget;

   bool can_build() const;

   /// @name What is built
   ///@{
   int type_index() const;
   const builds::BuildType& type() const;

   /// The ids of the targets the build type can be made for.
   std::vector<std::string> offered_targets() const;

   /// The target chosen last, or the first when the build type can't be made for it.
   std::string target_choice() const;
   std::vector<MenuEntry> type_entries();
   std::vector<MenuEntry> target_entries();
   MenuEntry emulator_menu(const Target& target);
   ///@}

   std::string key_of(const std::string& name) const;
   std::string recall(const std::string& name, const std::vector<std::string>& known) const;
   void remember(const std::string& name, const std::string& value);

   void start(const builds::BuildType& type, const std::vector<Target>& targets);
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
