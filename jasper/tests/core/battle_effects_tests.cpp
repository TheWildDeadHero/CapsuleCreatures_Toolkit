/// @file
/// Writes effect logic in the Effects panel, as blocks and as text.
#include <algorithm>

#include "battle_panels/logic/effects_panel.h"
#include "battle_panels/logic/logic_text_part.h"
#include "battles/logic/logic_owners.h"
#include "checks.h"
#include "test_battle.h"
#include "text.h"

using namespace jasper;
using namespace jasper::battle_edits;
using jasper::tests::TestBattle;
using views::EffectsPanel;

namespace
{

/// A move with a handler that does nothing yet.
struct Logic : TestBattle
{
   Logic() : shown(panel<EffectsPanel>(views::kEffectsPanel))
   {
      CHECK(shown.pick("move:Hit"));
      press(view(), "Add logic");
      ::jasper::pick(view(), "hook", "hit");
      press(view(), "Add handler");
   }

   Node view()
   {
      return shown.view();
   }

   std::string text() const
   {
      return logic_owners::text_of(project(), "move:Hit");
   }

   void insert(const std::string& id)
   {
      list_of(view(), "palette").select(id);
      press(view(), "insert statement");
   }

   EffectsPanel& shown;
};

/// The name of the hook that runs when a move hits, as the list shows it.
std::string shown_problem(const Node& view)
{
   for (const std::string& label : labels_of(view))
   {
      if (label.starts_with("Does not parse"))
      {
         return label;
      }
   }

   return "";
}

} // namespace

TEST(effects_are_written_as_blocks)
{
   Logic logic;
   logic.insert("Control/if");
   logic.insert("Actions/damage");
   CHECK_EQUAL(logic.text(), "move \"Hit\" {\n   hit {\n      if holder.alive {}\n      damage;\n   }\n}");
   press(logic.view(), "statement Up");
   list_of(logic.view(), "statements").drop("handlers/0/body/0", "handlers/0/body/1", false);
   CHECK_EQUAL(logic.text(),
               "move \"Hit\" {\n   hit {\n      if holder.alive {\n         damage;\n      }\n   }\n}");
   CHECK_EQUAL(logic.shown.picked()->text(), "handlers/0/body/0/then/0");
   press(logic.view(), "statement Delete");
   CHECK(TestBattle::shows(logic.view(), "The logic checks."));
}

TEST(effects_keep_a_wrong_expression_in_its_field)
{
   Logic logic;
   logic.insert("Control/if");
   enter(logic.view(), "cond", "holder.alive and");
   CHECK(logic.text().find("if holder.alive {}") != std::string::npos);
   enter(logic.view(), "cond", "target.hp > 3");
   CHECK(logic.text().find("if target.hp > 3 {}") != std::string::npos);
   press(logic.view(), "Replace by read");
   CHECK(logic.text().find("if holder.hp {}") != std::string::npos);
}

TEST(effects_that_do_not_parse_keep_their_blocks)
{
   Logic logic;
   logic.insert("Actions/damage");
   show_tab(logic.view(), EffectsPanel::kText);
   std::string key = "source " + logic.shown.file().value_or("");
   CodeNode code = code_of(logic.view(), key);
   code.commit(replaced(code.text, "damage;", "damage"));
   CHECK(logic.page.dirty());
   CHECK_EQUAL(shown_problem(logic.view()), "");

   // The logic is read when the typing stops.
   logic.host.run_waiting();
   CHECK(!shown_problem(logic.view()).empty());
   CHECK_EQUAL(code_of(logic.view(), key).marks.size(), size_t{1});
   show_tab(logic.view(), EffectsPanel::kBlocks);
   CHECK(TestBattle::shows(logic.view(), "Does not parse"));
   CHECK(list_of(logic.view(), "statements").entries.at(0).entries.at(0).text.find("damage") != std::string::npos);
   CHECK(!logic.shown.is_editable());
   logic.page.undo();
   CHECK(shown_problem(logic.view()).empty());
   CHECK(logic.shown.is_editable());
}

TEST(effects_take_typed_text_before_saving)
{
   Logic logic;
   show_tab(logic.view(), EffectsPanel::kText);
   CodeNode code = code_of(logic.view(), "source " + logic.shown.file().value_or(""));
   code.commit(code.text + "# a note\n");
   logic.page.save();
   CHECK(!logic.page.dirty());
   std::string file = logic.shown.file().value_or("");
   CHECK(logic.project().effect_source(file).data().text_or("text", "").ends_with("# a note\n"));
}

TEST(effects_go_to_another_entry_and_away)
{
   Logic logic;
   logic.host.answer([](Panel&) {});
   press(logic.view(), "Give to...");
   std::vector<OwnerRow> owners = logic_owners::all(logic.project());
   CHECK_EQUAL(owners.size(), size_t{1});
   CHECK_EQUAL(owners.front().id(), "move:Glare");
   CHECK_EQUAL(logic.shown.owner_id(), "move:Glare");
   press(logic.view(), "Remove logic");
   CHECK(logic_owners::all(logic.project()).empty());
}

TEST(effect_text_is_colored_and_completed)
{
   using Kind = CodeNode::SpanKind;
   std::string text = "move \"Hit\" { hit { damage 3; } } # all";
   std::vector<CodeNode::Span> spans = views::logic_colors(text);
   auto kind_at = [&](const std::string& word)
   {
      auto found = std::ranges::find(spans, text.find(word), &CodeNode::Span::start);
      return found != spans.end() ? std::optional(found->kind) : std::nullopt;
   };
   CHECK(kind_at("move") == Kind::Keyword);
   CHECK(kind_at("\"Hit\"") == Kind::Text);
   CHECK(kind_at("damage") == Kind::Type);
   CHECK(kind_at("3") == Kind::Number);
   CHECK(kind_at("# all") == Kind::Comment);

   // What stands before the last point is there already.
   std::vector<std::string> words = {"target.hp", "target.level", "tail"};
   CHECK_EQUAL(join(views::logic_completions("if Target.h", words), ","), "hp");
   CHECK_EQUAL(join(views::logic_completions("if ta", words), ","), "target.hp,target.level,tail");
   CHECK(views::logic_completions("if ", words).empty());
}
