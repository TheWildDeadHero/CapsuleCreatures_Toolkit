/// @file
/// Makes a test battle in the Bench panel and looks at what a run of it printed.
#include "battle_panels/logic/bench_panel.h"
#include "battles/battle_entries.h"
#include "battles/bench/choice_texts.h"
#include "battles/bench/scenario_check.h"
#include "checks.h"
#include "files.h"
#include "test_battle.h"
#include "text.h"

using namespace jasper;
using namespace jasper::battle_edits;
using jasper::tests::TestBattle;
using views::BenchPanel;

namespace
{

constexpr const char* kOutput = R"({"t": "bench", "manifest": "battle.json", "rng": "default", "scenario": "duel"}
{"t": "rng", "n": 1, "value": 7, "phase": "hit"}
{"t": "vm", "op": "damage", "owner": "move Hit", "hook": "hit", "pc": 2, "file": "battle.effects", "line": 2}
{"t": "line", "text": "Sprig used Hit!"}
)";

constexpr int kItemColumn = 2;
constexpr int kMovesColumn = 4;

struct Bench : TestBattle
{
   Bench() : shown(panel<BenchPanel>("bench"))
   {
      host.answer("duel");
      press(view(), "New...");
   }

   Node view()
   {
      return shown.view();
   }

   const json::Object& scenario() const
   {
      return shown.scenario()->data();
   }

   /// The last member of the first party.
   json::Object member() const
   {
      return *scenario().objects("parties").front()->objects("members").back();
   }

   BenchPanel& shown;
};

} // namespace

TEST(bench_makes_a_scenario_that_checks)
{
   Bench bench;
   CHECK(std::filesystem::exists(bench.files.path("game/bench/duel.json")));
   CHECK_EQUAL(bench.scenario().array("parties")->size(), size_t{2});
   CHECK(scenario_check::problems(bench.scenario(), &bench.project()).empty());
}

TEST(bench_changes_rows_as_texts)
{
   Bench bench;
   press(bench.view(), "Add member");
   table_of(bench.view(), "members").commit(1, kMovesColumn, "Hit, -, Glare");
   table_of(bench.view(), "members").commit(1, kItemColumn, "-");
   json::Object member = bench.member();
   CHECK_EQUAL(member.array("moves")->size(), size_t{3});
   CHECK((*member.array("moves"))[1].is_null());
   CHECK(member.contains("item") && member.get("item").is_null());
   table_of(bench.view(), "members").commit(1, 1, "many");
   CHECK(bench.member().get("level").integer() != nullptr);
   bench.page.undo();
   CHECK(!bench.member().contains("item"));
}

TEST(bench_keeps_choices_it_can_not_read)
{
   Bench bench;
   code_of(bench.view(), "choices").commit("first\nmove Hit @");
   CHECK(TestBattle::shows(bench.view(), "choices line 2"));
   CHECK(!bench.scenario().contains("choices"));
   code_of(bench.view(), "choices").commit("first\nmove Hit @1 | run");
   CHECK(!TestBattle::shows(bench.view(), "choices line 2"));
   CHECK_EQUAL(choice_texts::choices(*bench.scenario().array("choices")), "first\nmove Hit @1 | run");
}

TEST(bench_shows_keeps_and_compares_a_run)
{
   Bench bench;
   bench.shown.show_run(BenchRun(0, kOutput, "", "default"));
   CHECK(TestBattle::shows(bench.view(),
                           "Ran with the default generator: 1 transcript lines, 1 draws, 1 VM steps."));
   TableNode events = table_of(bench.view(), "events");
   CHECK_EQUAL(events.rows.size(), size_t{3});
   CHECK_EQUAL(events.rows[2][2].text, "1");
   press(bench.view(), "Save as expected");
   std::filesystem::path expected = bench.files.path("game/bench/duel.expected.txt");
   CHECK_EQUAL(read_text_file(expected), "Sprig used Hit!\n");
   CHECK(!bench.shown.scenario()->dirty());
   CHECK(TestBattle::shows(bench.view(), "PASS"));
   bench.files.write("game/bench/duel.expected.txt", "Sprig fled!\n");
   CHECK(TestBattle::shows(bench.view(), "expected: Sprig fled!"));
   table_of(bench.view(), "events").activate(1);
   CHECK_EQUAL(bench.page.panel(), views::kEffectsPanel);
}

TEST(bench_follows_a_rename)
{
   Bench bench;
   bench.project().edit("Rename", [&] { battle_entries::rename(bench.project(), "species", "Sprig", "Sprout"); });
   CHECK(bench.member().get("species").is("Sprout"));
}
