/// @file
/// See bench_run_part.h.
#include "battle_panels/logic/bench_run_part.h"

#include <algorithm>
#include <utility>

#include "battle_panels/fields.h"
#include "battle_panels/logic/bench_panel.h"
#include "battles/bench/generators.h"
#include "battles/bench/scenario_edits.h"
#include "battles/bench/scenario_words.h"
#include "battles/bench/toolchain.h"
#include "collections.h"
#include "files.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr size_t kMostRows = 1000;
constexpr Rgb kDrawn = {0xf6, 0xe3, 0x9a};
constexpr const char* kNotRun = "Not run yet.";
constexpr const char* kEventsFilter = "Events";

/// How often a run is asked how far it is, and how long it waits after a save, in seconds.
constexpr double kNewsPause = 0.2;
constexpr double kSavePause = 0.25;

/// The kinds of records a check box shows.
struct Filter
{
   std::string label;
   std::vector<std::string> kinds;
};

const std::vector<Filter>& all_filters()
{
   static const std::vector<Filter> kFilters = {
      {"Transcript", {BenchRun::kLine}},
      {"RNG", {BenchRun::kDraw}},
      {"VM", {BenchRun::kStep}},
      {kEventsFilter, {BenchRun::kEvent}},
      {"Other", {BenchRun::kRequest, BenchRun::kTrapped, BenchRun::kNote, BenchRun::kStop, BenchRun::kError}},
   };
   return kFilters;
}

TextStyle style_of(const std::string& kind)
{
   return kind == BenchRun::kError ? TextStyle::Error
      : kind == BenchRun::kNote ? TextStyle::Warning
      : kind == BenchRun::kEvent || kind == BenchRun::kStep || kind == BenchRun::kDraw ? TextStyle::Muted
      : TextStyle::Normal;
}

/// What opening a row does, or an empty text.
std::string tip_of(const std::optional<TracePosition>& from)
{
   if (!from)
   {
      return "";
   }

   return !from->file.empty() ? "Activate to open the source line in Logic > Effects"
      : !from->from_template.empty()
         ? message("Code of the ", from->from_template, " template (no source line): activate to open the owner in "
                   "Logic > Effects")
      : std::string();
}

} // namespace

BenchRunPart::BenchRunPart(BenchPanel& panel)
   : panel_(panel), shown_{"Transcript", "RNG", "VM", "Other"}, generator_(scenario_words::kDefaultGenerator),
     progress_(kNotRun)
{
}

void BenchRunPart::use_generator_of(const json::Object& scenario)
{
   generator_ = scenario_words::generator_of(scenario);
}

void BenchRunPart::forget()
{
   waiting_.clear();
   runner_.reset();
   last_.reset();
   progress_ = kNotRun;
}

void BenchRunPart::run_after_save()
{
   if (runs_on_save_ && runner_ == nullptr)
   {
      // Later, when everything that is saved together is on the disk.
      waiting_.set(panel_.wait(kSavePause, [this] { run(false); }));
   }
}

std::optional<Node> BenchRunPart::banner()
{
   if (!missing_)
   {
      missing_ = toolchain::missing();
   }

   if (missing_->empty())
   {
      return std::nullopt;
   }

   return nodes::row({
      nodes::label(toolchain::advice(*missing_), TextStyle::Warning).with({.key = "missing tools", .fills = true}),
      nodes::button("Check again", [this]
      {
         missing_ = toolchain::missing();
         panel_.refresh();
      }).with({.tip = "Look for CMake and a compiler"}),
   });
}

Node BenchRunPart::node(const BattleProject&, Document* scenario)
{
   bool can_run = scenario != nullptr && runner_ == nullptr && missing_ && missing_->empty();
   bool has_failed = last_ && !last_->is_ok();
   return nodes::column({
      controls(can_run),
      nodes::label(progress_, has_failed ? TextStyle::Error : TextStyle::Normal).with({.key = "progress"}),
      filters(),
      events(),
      comparing(scenario, can_run),
      verdict(scenario),
   });
}

Node BenchRunPart::controls(bool can_run)
{
   std::vector<std::string> names = {scenario_words::kDefaultGenerator};
   std::string tip =
      "default: the engine's generator; others: the ones the reference repo declares (compat/generators.json)";

   try
   {
      names = mapped(generators::all(panel_.project().engine()()), [](const auto& one) { return one.first; });
   }
   catch (const StudioError& error)
   {
      tip = message("Only the engine's generator: ", error.what());
   }

   return fields::row({
      fields::choice("Generator", names, generator_, panel_.keeps(generator_)).with({.tip = tip}),
      nodes::button("Run", [this] { run(false); })
         .with({.tip = "Build the bench from the saved battle data and run", .enabled = can_run}),
      nodes::button("Cancel", [this]
      {
         waiting_.clear();
         runner_.reset();
         progress_ = "Cancelled.";
         panel_.refresh();
      }).with({.tip = "Stop the build or the run", .enabled = runner_ != nullptr}),
      nodes::check("Run on save", runs_on_save_, panel_.keeps(runs_on_save_)),
   });
}

Node BenchRunPart::filters()
{
   std::vector<Node> parts;

   for (const Filter& one : all_filters())
   {
      parts.push_back(nodes::check(one.label, shown_.contains(one.label), [this, label = one.label](bool is_on)
      {
         if (is_on)
         {
            shown_.insert(label);
         }
         else
         {
            shown_.erase(label);
         }

         panel_.refresh();
      }));
   }

   parts.push_back(nodes::text("Filter", wanted_, panel_.keeps(wanted_))
                      .with({.key = "filter", .tip = "An owner, a hook or a text"}));
   return fields::row(parts);
}

void BenchRunPart::run(bool is_check)
{
   if (panel_.scenario() == nullptr || runner_ != nullptr)
   {
      return;
   }

   panel_.try_change("Run", [&]
   {
      BattleProject& battle = panel_.project();
      const json::Object& scenario = panel_.scenario()->data();
      std::vector<std::string> asked = scenario_words::traces_of(scenario);
      std::vector<std::string> traces = kept(scenario_words::traces(), [&](const std::string& name)
      {
         return name != scenario_words::kEvents || shown_.contains(kEventsFilter) || contains(asked, name);
      });
      runner_ = std::make_unique<BenchRunner>(BenchJob::of(battle, scenario, generator_, traces, battle.engine()()));
      progress_ = "starting...";
      is_check_ = is_check;
      waiting_.set(panel_.wait(kNewsPause, [this] { follow(); }));

      if (std::ranges::any_of(battle.edited_documents(), [](const auto& one) { return one->dirty(); }))
      {
         panel_.report("The bench runs the battle data as saved: save to include the unsaved edits.");
      }
   });
}

void BenchRunPart::follow()
{
   if (runner_ == nullptr)
   {
      return;
   }

   try
   {
      std::optional<BenchRun> made = runner_->go_on();

      if (made)
      {
         runner_.reset();
         take(*made);
         return;
      }

      waiting_.set(panel_.wait(kNewsPause, [this] { follow(); }));
      std::optional<std::string> news = runner_->news();

      if (!news)
      {
         return;
      }

      progress_ = *news;
   }
   catch (const StudioError& error)
   {
      runner_.reset();
      waiting_.clear();
      progress_ = message("Failed: ", error.what());
   }

   panel_.refresh();
}

void BenchRunPart::take(const BenchRun& made)
{
   std::vector<std::string> errors = made.errors();
   progress_ = !errors.empty() ? join(errors, "; ")
      : message("Ran with the ", made.generator(), " generator: ", made.of(BenchRun::kLine).size(),
                " transcript lines, ", made.of(BenchRun::kDraw).size(), " draws, ", made.of(BenchRun::kStep).size(),
                " VM steps.");
   last_ = made;
   panel_.refresh();
}

Node BenchRunPart::events()
{
   std::vector<std::string> kinds;

   for (const Filter& one : all_filters())
   {
      if (shown_.contains(one.label))
      {
         append(kinds, one.kinds);
      }
   }

   std::string wanted = lowered(trimmed(wanted_));
   std::vector<BenchEvent> all = last_ ? last_->events(kinds) : std::vector<BenchEvent>();
   all = kept(all, [&](const BenchEvent& one) { return lowered(one.text).find(wanted) != std::string::npos; });
   size_t hidden = all.size() > kMostRows ? all.size() - kMostRows : 0;
   all.resize(all.size() - hidden);

   TableNode table = {.columns = {{.title = "#"}, {.title = "Turn"}, {.title = "Draws"}, {.title = "Kind"},
                                  {.title = "What happened"}},
                      .rows = mapped(all, [this](const BenchEvent& one) { return cells(one); }),
                      .select = {}, .activate = {}, .commit = {}};
   table.activate = [this, places = mapped(all, [](const BenchEvent& one) { return one.index; })](int row)
   {
      // The run may be another one by now.
      size_t place = static_cast<size_t>(at(places, row));

      if (last_ && place < last_->records().size())
      {
         open_trace(json::Object(last_->records()[place]));
      }
   };
   return nodes::column({
      Node{.kind = std::move(table), .key = "events", .fills = true},
      hidden == 0 ? std::nullopt : std::optional(fields::note(message(hidden, " more; filter to see them."))),
   }).with({.fills = true});
}

std::vector<TableNode::Cell> BenchRunPart::cells(const BenchEvent& one) const
{
   std::optional<TracePosition> from = BenchRun::position(last_->records()[static_cast<size_t>(one.index)]);
   TableNode::Cell draws = {.text = ""};

   if (one.draws > 0)
   {
      draws = {.text = std::to_string(one.draws), .back = kDrawn,
               .tip = message(one.draws, " random draw(s) before this line")};
   }

   return {{.text = std::to_string(one.index)}, {.text = std::to_string(one.turn)}, draws, {.text = one.kind},
           {.text = one.text, .style = style_of(one.kind), .tip = tip_of(from)}};
}

void BenchRunPart::open_trace(const json::Object& record)
{
   std::optional<TracePosition> from = BenchRun::position(record);

   if (!from || from->owner.empty())
   {
      return;
   }

   BattlePage& page = panel_.page();
   page.open_logic(from->owner);

   if (panel_.project().effects().contains(from->file))
   {
      page.open_logic_text(from->file, from->line);
      return;
   }

   std::string what = !from->from_template.empty() ? message("the ", from->from_template, " template")
      : !from->file.empty() ? from->file : "generated code";
   panel_.report(message(from->owner, " ", from->hook, " pc ", from->step, ": ", what, " (no source line to show)"));
}

Node BenchRunPart::comparing(Document* scenario, bool can_run)
{
   return nodes::row({
      nodes::button("Save as expected", [this] { save_expected(); })
         .with({.tip = "Save the scenario and its transcript as a regression test (NAME.expected.txt)",
                .enabled = scenario != nullptr && last_ && last_->is_ok() && runner_ == nullptr}),
      nodes::button("Check", [this] { run(true); })
         .with({.tip = "Run and compare the transcript with the expected one",
                .enabled = can_run && scenario_edits::expected_path(*scenario)}),
   });
}

void BenchRunPart::save_expected()
{
   panel_.try_change("Save as expected", [&]
   {
      Document& scenario = *panel_.scenario();
      std::filesystem::path made = scenario_edits::save_expected(scenario, last_->transcript());
      panel_.report(message("Saved ", scenario.path().filename().string(), " and ", made.filename().string()));
   });
}

std::optional<Node> BenchRunPart::verdict(const Document* scenario) const
{
   if (scenario == nullptr || !last_)
   {
      return std::nullopt;
   }

   std::optional<std::filesystem::path> path = scenario_edits::expected_path(*scenario);

   if (!path)
   {
      return is_check_ ? std::optional(nodes::label("No expected transcript yet: Save as expected makes one."))
                       : std::nullopt;
   }

   std::string name = path->filename().string();
   std::optional<std::string> wrong;

   if (!std::filesystem::exists(*path))
   {
      wrong = message("The expected transcript ", name, " is missing.");
   }
   else
   {
      std::string expected = replaced(read_text_file(*path), "\r\n", "\n");
      std::optional<std::string> found = scenario_edits::difference(expected, last_->transcript(), name);
      wrong = found ? std::optional("FAIL: " + *found) : std::nullopt;
   }

   return nodes::label(wrong.value_or(message("PASS: the transcript matches ", name)),
                       wrong ? TextStyle::Error : TextStyle::Normal).with({.key = "check"});
}

} // namespace jasper::battle_edits::views
