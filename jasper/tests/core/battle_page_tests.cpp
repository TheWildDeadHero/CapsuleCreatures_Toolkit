/// @file
/// Uses the Battle page as a person does, on new battle data with a few entries.
#include "battles/content/ai_edits.h"
#include "checks.h"
#include "files.h"
#include "test_battle.h"
#include "text.h"

using namespace jasper;
using namespace jasper::battle_edits;
using jasper::tests::TestBattle;

TEST(battle_page_shows_every_panel_of_new_data)
{
   TestBattle battle;

   for (Panel* one : battle.page.inner_panels())
   {
      auto& panel = dynamic_cast<views::BattlePanel&>(*one);
      battle.page.show_panel(panel.id());
      CHECK_EQUAL(battle.page.panel(), panel.id());

      // A panel that can't show its part of the battle is an error alone.
      CHECK(!std::holds_alternative<LabelNode>(panel.view().kind));
   }

   CHECK_EQUAL(battle.page.problem().value_or(""), "");
   CHECK(TestBattle::shows(battle.page.view(), "battle data compiles"));
}

TEST(battle_page_without_data_offers_to_make_some)
{
   BattlePage page;
   CHECK(TestBattle::shows(page.view(), "This game has no battle data."));
   CHECK(!page.dirty());

   for (Panel* one : page.inner_panels())
   {
      CHECK(TestBattle::shows(one->view(), "No battle data"));
   }
}

TEST(battle_page_migrates_an_older_chart)
{
   TestBattle battle;
   battle.project().edit("Old chart", [&]
   {
      json::Object fire, chart;
      fire.set("Water", json::Value(0.5));
      fire.set("Fire", 1);
      chart.set("Fire", fire);
      battle.project().live("chart").set("chart", chart);
   });
   press(battle.page.view(), "Migrate stages and chart");
   const json::Object* chart = battle.project().data_of("chart").child("chart");
   CHECK(chart != nullptr && chart->child("matchups") != nullptr);
   CHECK(chart->child("matchups")->child("Fire")->get("Water").is("half"));
   CHECK(!TestBattle::shows(battle.page.view(), "of an older version"));
}

TEST(battle_page_undoes_and_saves)
{
   TestBattle battle;
   std::string before = read_text_file(battle.files.path("game/battle.json"));
   CHECK(battle.page.dirty());
   battle.page.undo();
   CHECK(battle.project().names("species").empty());
   battle.page.redo();
   CHECK_EQUAL(join(battle.project().names("species"), ","), "Sprig");
   battle.page.save();
   CHECK(!battle.page.dirty());
   CHECK(before != read_text_file(battle.files.path("game/battle.json")));
}

TEST(battle_page_splits_data_in_one_file)
{
   TestBattle battle;
   std::filesystem::path path = battle.files.path("game/old.json");
   battle.files.write("game/old.json", R"({"schema": "capsule.battle/1", "ruleset": "ruleset.json",
                                               "stats": ["hp"], "moves": []})");
   battle.host.answer(path.string());

   for (const PageMenu& menu : battle.page.menus())
   {
      for (const MenuEntry& entry : menu.entries)
      {
         if (entry.label == "Open battle data...")
         {
            entry.click();
         }
      }
   }

   CHECK(battle.page.project() == nullptr);
   CHECK(TestBattle::shows(battle.page.view(), "Split battle data"));
}

TEST(battle_page_adds_changes_and_removes_a_pipeline_step)
{
   TestBattle battle;
   auto& panel = battle.panel("pipelines");
   size_t count = table_of(panel.view(), "steps").rows.size();
   press(panel.view(), "Add let");
   CHECK_EQUAL(table_of(panel.view(), "steps").rows.size(), count + 1);
   enter(panel.view(), "Expression", "missing + 1");
   CHECK(battle.page.problem().value_or("").find("missing") != std::string::npos ||
         TestBattle::shows(panel.view(), "missing"));
   battle.page.undo();
   press(panel.view(), "Remove");
   CHECK_EQUAL(table_of(panel.view(), "steps").rows.size(), count);
   CHECK_EQUAL(battle.page.problem().value_or(""), "");
}

TEST(battle_page_works_a_hit_out)
{
   TestBattle battle;
   auto& panel = battle.panel("pipelines");
   CHECK(TestBattle::shows(panel.view(), "A hit needs a species and a move that does damage.") ||
         TestBattle::shows(panel.view(), "Damage "));
   show_tab(panel.view(), "points");
   battle.host.answer("fury");
   press(panel.view(), "Add point...");
   CHECK(TestBattle::shows(panel.view(), "Sources run in the order listed"));
   CHECK_EQUAL(table_of(panel.view(), "points").rows.back().front().text, "fury");
}

TEST(battle_page_tries_a_formula)
{
   TestBattle battle;
   auto& panel = battle.panel(views::kFormulasPanel);
   battle.host.answer("answer");
   battle.host.answer("");
   press(panel.view(), "Add named formula...");
   CHECK(panel.pick("answer"));
   constexpr int kHighest = 3;
   table_of(panel.view(), "formulas").commit(table_of(panel.view(), "formulas").selected, kHighest, "99");
   enter(panel.view(), "Expression", "6 * 7");
   CHECK(TestBattle::shows(panel.view(), "= 42"));
   enter(panel.view(), "Expression", "missing + 1");
   CHECK(TestBattle::shows(panel.view(), "missing"));
   battle.page.undo();
   CHECK(TestBattle::shows(panel.view(), "= 42"));
}

TEST(battle_page_adds_an_ai_profile)
{
   TestBattle battle;
   auto& panel = battle.panel("ai");
   battle.host.answer("Careful");
   press(panel.view(), "New");
   CHECK(contains(ai_edits::names(battle.project()), "Careful"));
   press(panel.view(), "Default");
   CHECK_EQUAL(ai_edits::default_name(battle.project()).value_or(""), "Careful");
   CHECK_EQUAL(battle.page.problem().value_or(""), "");
}
