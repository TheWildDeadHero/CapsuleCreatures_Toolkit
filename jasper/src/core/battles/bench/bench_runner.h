/// @file
/// Builds a game's bench and runs a scenario in it.
#pragma once

#include <chrono>
#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/bench/bench_run.h"
#include "programs/programs.h"

namespace jasper::battle_edits
{

/// A scenario to run and what to build for it. Nothing in it is shared with what is open.
struct BenchJob
{
   std::filesystem::path engine;
   std::filesystem::path battle;      ///< The battle data as it is saved.
   std::filesystem::path cache;       ///< The folder it is built in.
   std::string cache_name;            ///< The same as messages show it.
   std::string generator;
   std::filesystem::path source;      ///< The generator's source file (empty: the engine's own).
   json::Object scenario;
   std::vector<std::string> traces;

   /// Checks a scenario and makes its job; throws DocumentError.
   static BenchJob of(const BattleProject& project, const json::Object& scenario, const std::string& generator,
                      const std::vector<std::string>& traces, const std::filesystem::path& engine);
};

/// Does a job beside everything else: ask it now and then to go on. Letting go of it ends what it started.
class BenchRunner
{
public:
   /// Starts the work; throws DocumentError.
   explicit BenchRunner(BenchJob job);

   /// Takes up what happened since the last call and starts the next step; throws DocumentError when one failed.
   /// @return the run, once it is over
   std::optional<BenchRun> go_on();

   /// Waits until something happens, but not longer than some time.
   void wait(std::chrono::milliseconds longest);

   /// The last message since the last call, or nothing.
   std::optional<std::string> news();

private:
   using Clock = std::chrono::steady_clock;

   enum class Stage
   {
      Configure,
      Build,
      Run,
   };

   void start(Stage stage);
   std::filesystem::path program_file() const;

   BenchJob job_;
   Stage stage_ = Stage::Configure;
   std::unique_ptr<RunningProgram> program_;
   Clock::time_point begun_ = {};
   std::string output_;
   std::string errors_;
   std::optional<std::string> news_;
};

} // namespace jasper::battle_edits
