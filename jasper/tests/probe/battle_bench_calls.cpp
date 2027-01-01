/// @file
/// The test bench of battles, for comparisons.
#include "battle_steps.h"
#include "battles/bench/bench_runner.h"
#include "battles/bench/choice_texts.h"
#include "battles/bench/generators.h"
#include "battles/bench/scenario_cells.h"
#include "battles/bench/scenario_check.h"
#include "battles/bench/scenario_edits.h"
#include "calls.h"
#include "files.h"

namespace jasper::probe
{

using namespace battle_edits;

namespace
{

json::Value shown(const BenchRun& run)
{
   static const std::vector<std::string> kKinds = {
      BenchRun::kLine,    BenchRun::kDraw, BenchRun::kStep, BenchRun::kEvent, BenchRun::kRequest,
      BenchRun::kTrapped, BenchRun::kNote, BenchRun::kStop, BenchRun::kError,
   };
   json::Array events;
   json::Array places;

   for (const BenchEvent& one : run.events(kKinds))
   {
      events.add(json::Array{one.index, one.kind, one.turn, one.text, one.draws});
   }

   for (const json::Object* record : run.of(BenchRun::kStep))
   {
      if (std::optional<TracePosition> one = BenchRun::position(*record))
      {
         places.add(json::Array{one->owner, one->hook, one->step, one->file, one->line, one->column,
                                one->from_template});
      }
   }

   return json::Object{{"transcript", run.transcript()},
                       {"errors", json::Array::of(run.errors())},
                       {"ok", run.is_ok()},
                       {"events", std::move(events)},
                       {"places", std::move(places)}};
}

} // namespace

json::Value check_scenario(const json::Object& request)
{
   const json::Object& scenario = *request.child("scenario");

   if (!request.contains("path"))
   {
      return json::Array::of(scenario_check::problems(scenario));
   }

   std::unique_ptr<BattleProject> project = opened_battle(request);
   return json::Array::of(scenario_check::problems(scenario, project.get()));
}

json::Value start_scenario(const json::Object& request)
{
   return scenario_edits::start(*opened_battle(request), "made");
}

json::Value scenario_rows(const json::Object& request)
{
   std::string table = request.text_or("table", "");
   const std::vector<ScenarioColumn>& columns = table == "parties"   ? scenario_cells::parties()
                                                : table == "members" ? scenario_cells::members()
                                                                     : scenario_cells::pokes();
   const json::Object* old = request.child("row");

   if (const json::Array* texts = request.array("texts"))
   {
      return json::Array{scenario_cells::row(texts->texts(), columns, old != nullptr ? *old : json::Object())};
   }

   return json::Array::of(scenario_cells::texts(*old, columns));
}

json::Value read_scenario_choices(const json::Object& request)
{
   return choice_texts::read_choices(*request.text("text"));
}

json::Value read_scenario_answers(const json::Object& request)
{
   return choice_texts::read_answers(*request.text("text"));
}

json::Value write_scenario_texts(const json::Object& request)
{
   return json::Array{choice_texts::choices(*request.array("choices")),
                      choice_texts::answers(*request.array("answers"))};
}

json::Value compare_bench_texts(const json::Object& request)
{
   std::optional<std::string> found =
      scenario_edits::difference(*request.text("wanted"), *request.text("got"), "name");
   return found ? json::Value(*found) : json::Value();
}

json::Value read_generators(const json::Object& request)
{
   json::Object found;
   OrderedMap<std::filesystem::path> read = generators::read(*request.text("path"));

   for (const auto& [name, source] : read)
   {
      found.set(name, source.string());
   }

   return found;
}

json::Value read_bench_records(const json::Object& request)
{
   return shown(BenchRun(static_cast<int>(request.integer("status", 0)), *request.text("output"),
                         *request.text("errors"), "default"));
}

json::Value run_bench(const json::Object& request)
{
   constexpr std::chrono::milliseconds kLookInterval{50};
   BenchRunner runner({.engine = *request.text("engine"),
                       .battle = full_path(*request.text("path")),
                       .cache = *request.text("cache"),
                       .cache_name = "cache",
                       .generator = "default",
                       .source = {},
                       .scenario = *request.child("scenario"),
                       .traces = request.array("traces")->texts()});

   while (true)
   {
      runner.wait(kLookInterval);

      if (std::optional<BenchRun> run = runner.go_on())
      {
         return shown(*run);
      }
   }
}

} // namespace jasper::probe
