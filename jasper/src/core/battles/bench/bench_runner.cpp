/// @file
/// See bench_runner.h.
#include "battles/bench/bench_runner.h"

#include <algorithm>
#include <map>
#include <thread>

#include "battles/bench/generators.h"
#include "battles/bench/scenario_check.h"
#include "battles/bench/scenario_files.h"
#include "battles/bench/toolchain.h"
#include "battles/entry_tools.h"
#include "documents/document.h"
#include "files.h"

namespace jasper::battle_edits
{

namespace
{

constexpr const char* kBuildFolder = "build";
constexpr const char* kTarget = "capsule_bench_game";
constexpr const char* kCacheFile = "CMakeCache.txt";
constexpr size_t kLongestLog = 4000;
constexpr std::chrono::seconds kPatience{120};    ///< How long a scenario may run.

using Settings = std::map<std::string, std::string>;

/// What a build folder is configured with.
Settings read_cache(const std::filesystem::path& folder)
{
   std::filesystem::path path = folder / kCacheFile;
   Settings found;

   if (!is_there(path))
   {
      return found;
   }

   // A line is "NAME:TYPE=VALUE".
   for (const std::string& line : lines_of(read_text_file(path)))
   {
      size_t equal = line.find('=');
      size_t colon = line.find(':');

      if (colon != std::string::npos && equal != std::string::npos && colon > 0 && equal > colon)
      {
         found[line.substr(0, colon)] = line.substr(equal + 1);
      }
   }

   return found;
}

Settings settings_of(const BenchJob& job)
{
   return {{"CAPSULE_BENCH_MANIFEST", job.battle.string()},
           {"CAPSULE_BENCH_RNG", job.generator},
           {"CAPSULE_BENCH_RNG_SOURCE", job.source.string()}};
}

} // namespace

BenchJob BenchJob::of(const BattleProject& project, const json::Object& scenario, const std::string& generator,
                      const std::vector<std::string>& traces, const std::filesystem::path& engine)
{
   std::vector<std::string> problems = scenario_check::problems(scenario);

   if (!problems.empty())
   {
      deny(join(problems, "; "));
   }

   std::filesystem::path cache =
      full_path(scenario_files::game_folder(project)) / kBuildFolder / scenario_files::kFolder / generator;
   return {.engine = engine,
           .battle = full_path(project.battle().path()),
           .cache = cache,
           .cache_name = scenario_files::relative(project, cache),
           .generator = generator,
           .source = generators::source_of(generator, engine),
           .scenario = scenario,
           .traces = traces};
}

BenchRunner::BenchRunner(BenchJob job) : job_(std::move(job))
{
   if (std::vector<std::string> missing = toolchain::missing(); !missing.empty())
   {
      deny(toolchain::advice(missing));
   }

   Settings cached = read_cache(job_.cache);
   Settings wanted = settings_of(job_);
   bool is_configured = std::ranges::all_of(wanted, [&](const auto& one)
   {
      auto found = cached.find(one.first);
      return (found != cached.end() ? found->second : "") == one.second;
   });
   start(is_configured ? Stage::Build : Stage::Configure);
   news_ = cached.empty() ? message("configure: configuring the bench in ", job_.cache_name,
                                    " (the first build of this folder compiles the engine's battle modules: a minute "
                                    "or two)")
                          : "build: rebuilding the bench (only what changed since the last build)";
}

std::optional<BenchRun> BenchRunner::go_on()
{
   // Asked before the lines are taken, so none is missed.
   std::optional<int> status = program_->exit_code();

   for (const PrintedLine& line : program_->new_lines())
   {
      (line.is_error ? errors_ : output_) += line.text + "\n";

      if (stage_ != Stage::Run)
      {
         news_ = "log: " + line.text;
      }
   }

   if (!status)
   {
      if (stage_ == Stage::Run && Clock::now() - begun_ > kPatience)
      {
         deny(kTarget, " took longer than ", int64_t{kPatience.count()}, " s");
      }

      return std::nullopt;
   }

   if (stage_ == Stage::Run)
   {
      return BenchRun(*status, output_, errors_, job_.generator);
   }

   if (*status != 0)
   {
      std::string log = output_ + errors_;
      deny(stage_ == Stage::Configure ? "configuring" : "building", " the bench failed:\n",
           log.substr(log.size() - std::min(log.size(), kLongestLog)));
   }

   start(stage_ == Stage::Configure ? Stage::Build : Stage::Run);
   return std::nullopt;
}

void BenchRunner::wait(std::chrono::milliseconds longest)
{
   program_->wait(longest);
}

std::optional<std::string> BenchRunner::news()
{
   return std::exchange(news_, std::nullopt);
}

void BenchRunner::start(Stage stage)
{
   ProgramStart next;

   switch (stage)
   {
   case Stage::Configure:
      next.command = {toolchain::kCmake, "-S", job_.engine.string(), "-B", job_.cache.string(),
                      "-DCAPSULE_PLATFORM=headless", "-DCMAKE_BUILD_TYPE=Release"};

      for (const auto& [key, value] : settings_of(job_))
      {
         next.command.push_back(message("-D", key, "=", value));
      }

      break;

   case Stage::Build:
      next.command = {toolchain::kCmake, "--build", job_.cache.string(), "--target", kTarget, "-j",
                      std::to_string(std::max(std::thread::hardware_concurrency(), 1U))};
      break;

   default:
      if (!is_there(program_file()))
      {
         deny(program_file().string(), ": the build made no bench");
      }

      next.command = {program_file().string(), "-"};
      next.input = json::format_flat(job_.scenario);

      if (!job_.traces.empty())
      {
         next.command.insert(next.command.end(), {"--trace", join(job_.traces, ",")});
      }

      news_ = "run: running the scenario";
      break;
   }

   stage_ = stage;
   output_.clear();
   errors_.clear();
   begun_ = Clock::now();
   program_ = std::make_unique<RunningProgram>(next);
}

std::filesystem::path BenchRunner::program_file() const
{
   return job_.cache / kTarget;
}

} // namespace jasper::battle_edits
