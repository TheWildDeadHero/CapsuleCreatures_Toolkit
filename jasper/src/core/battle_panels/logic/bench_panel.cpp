/// @file
/// See bench_panel.h.
#include "battle_panels/logic/bench_panel.h"

#include <algorithm>

#include "battle_panels/fields.h"
#include "battle_panels/logic/bench_form_part.h"
#include "battle_panels/logic/bench_run_part.h"
#include "battle_panels/logic/logic_panels.h"
#include "battles/bench/scenario_edits.h"
#include "battles/bench/scenario_files.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr float kListWidth = 26;

} // namespace

BenchPanel::BenchPanel(BattlePage& page)
   : BattlePanel(page, "bench", "Bench"), form_(std::make_unique<BenchFormPart>(*this)),
     run_(std::make_unique<BenchRunPart>(*this))
{
}

BenchPanel::~BenchPanel() = default;

std::vector<std::filesystem::path> BenchPanel::files(const BattleProject& battle)
{
   std::vector<std::filesystem::path> found = scenario_files::all(battle);

   for (const auto& [key, scenario] : battle.scenarios())
   {
      if (std::ranges::find(found, scenario->path()) == found.end() && std::filesystem::exists(scenario->path()))
      {
         found.push_back(scenario->path());
      }
   }

   return found;
}

std::shared_ptr<Document> BenchPanel::open(std::string* problem) const
{
   std::vector<std::filesystem::path> all = files(project());

   if (all.empty())
   {
      return nullptr;
   }

   const std::filesystem::path& path = std::ranges::find(all, picked_) != all.end() ? picked_ : all.front();

   try
   {
      return scenario_files::open(project(), path);
   }
   catch (const StudioError& error)
   {
      if (problem != nullptr)
      {
         *problem = message(path.filename().string(), ": ", error.what());
      }

      return nullptr;
   }
}

Document* BenchPanel::scenario() const
{
   // The battle keeps what it opened.
   return open(nullptr).get();
}

Document& BenchPanel::document(const BattleProject& battle) const
{
   Document* now = scenario();
   return now != nullptr ? *now : battle.battle();
}

bool BenchPanel::change(const std::string& label, const std::function<void(json::Object& scenario)>& change)
{
   Document* now = scenario();
   return now != nullptr && edit(label, [&] { now->edit(label, [&] { change(now->edit_data()); }); });
}

bool BenchPanel::pick(const std::string& path)
{
   picked_ = path;
   form_->forget();
   Document* now = scenario();

   if (now != nullptr)
   {
      run_->use_generator_of(now->data());
   }

   refresh();
   return now != nullptr;
}

void BenchPanel::show_run(const BenchRun& made)
{
   run_->take(made);
}

void BenchPanel::saved()
{
   run_->run_after_save();
}

void BenchPanel::reset()
{
   BattlePanel::reset();
   form_->forget();
   run_->forget();
   picked_.clear();
}

Node BenchPanel::build(BattleProject& battle)
{
   std::string problem;
   std::shared_ptr<Document> now = open(&problem);
   Node form = now != nullptr ? nodes::scroll(form_->node(battle, now->data())).with({.key = "form", .fills = true})
      : problem.empty() ? nodes::label("There is no scenario yet.") : nodes::label(problem, TextStyle::Error);
   return nodes::column({
      run_->banner(),
      nodes::split(true, {list_node(battle, now.get()), form, run_->node(battle, now.get())}).with({.fills = true}),
   });
}

Node BenchPanel::list_node(const BattleProject& battle, const Document* now)
{
   std::vector<ListEntry> entries;

   for (const std::filesystem::path& path : files(battle))
   {
      bool is_dirty = std::ranges::any_of(battle.scenarios(), [&](const auto& one)
      {
         return one.second->path() == path && one.second->dirty();
      });
      entries.push_back({.id = path.string(), .text = scenario_files::relative(battle, path) + (is_dirty ? " *" : "")});
   }

   std::string chosen = now != nullptr ? now->path().string() : picked_.string();
   return nodes::column({
      nodes::label("Scenarios (bench/)", TextStyle::Heading),
      nodes::list(std::move(entries), chosen, [this](const std::string& path) { pick(path); })
         .with({.key = "scenarios", .fills = true}),
      nodes::row({
         nodes::button("New...", [this]
         {
            ask_name("New scenario", "", [this](const std::string& name)
            {
               std::filesystem::path made;

               if (try_change("New scenario", [&] { made = scenario_edits::create(project(), name)->path(); }))
               {
                  pick(made.string());
               }
            }, "Name (bench/NAME.json)");
         }).with({.tip = "A scenario from the battle data's parties"}),
         nodes::button("Reload", [this] { refresh(); }).with({.tip = "Read the bench folder again"}),
      }),
      nodes::button("Save scenario", [this] { save(); })
         .with({.tip = "Write the scenario's file", .enabled = now != nullptr && now->dirty()}),
      !scenario_files::has_old_keys(battle) ? std::nullopt
         : std::optional(nodes::button("Migrate scenarios", [this] { migrate(); })
              .with({.tip = "Rename the retired poke keys (status_turns -> status_counter, escalation -> status_aux) "
                            "in every scenario; Save all writes them"})),
   }).with({.width = kListWidth});
}

void BenchPanel::save()
{
   Document* now = scenario();

   if (now != nullptr && try_change("Save scenario", [&] { now->save(); }))
   {
      report("Saved " + now->path().filename().string());
      saved();
   }
}

void BenchPanel::migrate()
{
   size_t count = 0;

   if (try_change("Migrate scenarios", [&] { count = scenario_files::migrate(project()).size(); }))
   {
      report(message("Migrated ", count, " poke key(s); Save all writes them"));
   }
}

std::unique_ptr<BattlePanel> bench_panel(BattlePage& page)
{
   return std::make_unique<BenchPanel>(page);
}

} // namespace jasper::battle_edits::views
