/// @file
/// Running a test battle, and what happened in it.
#pragma once

#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/bench/bench_run.h"
#include "battles/bench/bench_runner.h"
#include "panels/node.h"
#include "panels/panel.h"

namespace jasper::battle_edits::views
{

class BenchPanel;

class BenchRunPart
{
public:
   explicit BenchRunPart(BenchPanel& panel);

   /// Takes the random number generator a scenario asks for.
   void use_generator_of(const json::Object& scenario);

   /// Stops what runs and forgets what ran.
   void forget();

   /// Shows what a run did.
   void take(const BenchRun& made);

   /// Runs the scenario a moment after files were saved, if the user wants that.
   void run_after_save();

   /// What is missing on this computer to build a bench, or nothing.
   std::optional<Node> banner();

   Node node(const BattleProject& battle, Document* scenario);

private:
   void run(bool is_check);

   /// Takes up how far the run is, and waits again.
   void follow();

   Node controls(bool can_run);
   Node filters();
   Node events();
   std::vector<TableNode::Cell> cells(const BenchEvent& one) const;
   Node comparing(Document* scenario, bool can_run);
   void open_trace(const json::Object& record);
   void save_expected();

   /// How the last run's lines compare with what is expected, or nothing.
   std::optional<Node> verdict(const Document* scenario) const;

   BenchPanel& panel_;
   std::optional<std::vector<std::string>> missing_;   ///< Nothing until it was looked for.
   std::unique_ptr<BenchRunner> runner_;               ///< Null while nothing runs.
   SingleWait waiting_;
   std::optional<BenchRun> last_;
   std::set<std::string> shown_;                       ///< The filters that are on.
   std::string generator_;
   std::string progress_;
   std::string wanted_;                                ///< Only events with this text are shown.
   bool runs_on_save_ = false;
   bool is_check_ = false;                             ///< Whether the last run was started to compare it.
};

} // namespace jasper::battle_edits::views
