/// @file
/// The Turn panel: who acts first, and what a turn's end runs.
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/entry_tools.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/turn.h"
#include "collections.h"
#include "compilers/battles/turn_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

namespace turns = battles::turn_compiler;

constexpr const char* kNote =
   "The turn: who acts first (brackets, then speed, then the tie rule), the order hooks are dispatched in, and what "
   "the end of each turn runs. Grey: the engine's default (the manifest leaves it out).";
constexpr const char* kDefaultTip = "engine default (the manifest leaves it out)";
constexpr const char* kEggRules = "rules";

std::string choice_title(const std::string& key)
{
   return key == turn::kTie        ? "Speed tie"
          : key == turn::kSendOut  ? "Send out"
          : key == turn::kSwitchIn ? "Switch-in hooks"
                                   : key;
}

/// What a choice is set to; its key can name a part of an object ("object.part").
std::optional<std::string> chosen(const json::Object& value, const std::string& key)
{
   auto [part, name] = split_once(key, '.');
   const json::Object* inner = name.empty() ? &value : value.child(part);
   return inner == nullptr ? std::nullopt : text_in(*inner, name.empty() ? part : name);
}

class TurnPanel : public BattlePanel
{
public:
   explicit TurnPanel(BattlePage& page)
      : BattlePanel(page, "turn", "Turn"), phases_(*this, "phases"), order_(*this, "effect order")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      turn::Value now = turn::value_of(battle);
      std::optional<std::string> problem = turn::problem_of(battle);
      return fields::page({
         fields::note(kNote),
         problem ? std::optional(nodes::label(*problem, TextStyle::Error)) : std::nullopt,
         brackets(now),
         order_of(battle, now),
         end_of_turn(battle, now.usual.contains(turn::kEnd)),
      });
   }

private:
   Node reset_button(const std::string& key, const std::string& tip)
   {
      return nodes::button("Engine default", [this, key]
      {
         edit("Engine default", [&] { turn::reset(project(), key); });
      }).with({.key = "reset " + key, .tip = tip});
   }

   Node brackets(const turn::Value& now)
   {
      const json::Object* stated = now.value.child(turn::kBrackets);
      json::Object given = stated != nullptr ? *stated : json::Object();
      bool is_priority = given.get(turn::kMoveBracket).is(turns::kMovePriority);
      auto set = [this](const std::string& name, const json::Value& value)
      {
         edit("Turn bracket", [&] { turn::set_bracket(project(), name, value); });
      };
      std::vector<Node> parts = mapped(turn::bracket_names(), [&](const std::string& name)
      {
         bool is_usual = now.usual.contains(message(turn::kBrackets, ".", name));
         return nodes::number(name, given.integer(name, 0), turns::kMinBracket, turns::kMaxBracket,
                              [set, name](int64_t value) { set(name, value); })
            .with({.tip = is_usual ? kDefaultTip : "", .enabled = name != turn::kMoveBracket || !is_priority});
      });
      parts.push_back(nodes::check("each move's priority", is_priority, [set](bool is_on)
      {
         set(turn::kMoveBracket, is_on ? json::Value(turns::kMovePriority) : json::Value(int64_t{0}));
      }));
      parts.push_back(reset_button(turn::kBrackets, "The engine's brackets"));
      return fields::group("Action brackets (bigger acts first)", {fields::row(parts)});
   }

   Node order_of(const BattleProject& battle, const turn::Value& now)
   {
      std::vector<Node> parts = mapped(turn::choices(), [&](const auto& one)
      {
         return fields::choice(choice_title(one.first), one.second, chosen(now.value, one.first),
                               [this, key = one.first](const std::string& name)
         {
            edit("Turn " + key, [&] { turn::set_choice(project(), key, name); });
         }).with({.tip = now.usual.contains(one.first) ? kDefaultTip : ""});
      });
      bool eggs = !kept(nurseries::refusals(battle), [](const EggRefusal& one)
      {
         return one.system == kEggRules && one.is_allowed;
      }).empty();
      parts.push_back(nodes::check("Eggs may battle", eggs, [this](bool is_on)
      {
         edit("Eggs may battle", [&] { nurseries::set_refusal(project(), kEggRules, "", is_on); });
      }).with({.tip = "Battle setup sends no egg in unless this is on (rules.allow_eggs)"}));

      std::vector<std::string> sources = turn::effect_order(battle);
      TextStyle style = now.usual.contains(turn::kOrder) ? TextStyle::Muted : TextStyle::Normal;
      RowActions actions;
      actions.move = [this, sources](int row, int by)
      {
         edit("Effect order", [&] { turn::move_source(project(), at(sources, row), by); });
      };
      actions.more = [this](std::optional<int>)
      {
         return std::vector<Node>{reset_button(turn::kOrder, "The engine's order")};
      };
      return fields::group("Order", {
         fields::row(parts),
         order_.node({{.title = "Effect order"}},
                     mapped(sources, [&](const std::string& name) { return Cells{styled(name, style)}; }), actions),
      });
   }

   Node end_of_turn(const BattleProject& battle, bool is_usual)
   {
      std::vector<PhaseRow> rows = turn::phases(battle);
      std::optional<int> now = phases_.picked(count_of(rows));
      TextStyle style = is_usual ? TextStyle::Muted : TextStyle::Normal;
      RowActions actions;
      actions.add = [this, now]
      {
         ask_one("Add phase", "Phase", turns::end_phases(), [this, now](const std::string& run)
         {
            edit("Add phase", [&] { turn::add_phase(project(), run, now ? std::optional(*now + 1) : std::nullopt); });
         });
      };
      actions.remove = [this](int row) { edit("Remove phase", [&] { turn::remove_phase(project(), row); }); };
      actions.move = [this](int row, int by)
      {
         edit("Move phase", [&] { turn::move_phase_to(project(), row, row + by); });
      };
      actions.more = [this](std::optional<int>)
      {
         return std::vector<Node>{reset_button(turn::kEnd, "The engine's phases")};
      };
      Node table = phases_.node(
         {{.title = "#"}, {.title = "Phase"}, {.title = "Runs"}},
         mapped(rows, [&](const PhaseRow& one)
         {
            return Cells{{std::to_string(one.index)}, styled(one.run.value_or("?"), style),
                         {one.run == turn::kBattlers ? join(one.runs, ", ") : one.each ? "each " + *one.each : ""}};
         }), actions);
      return fields::group("End of turn, in order", {
         table,
         now ? std::optional(phase(battle, at(rows, *now))) : std::nullopt,
      });
   }

   Node phase(const BattleProject& battle, const PhaseRow& row)
   {
      std::vector<std::string> all = row.runs;
      append(all, without(turn::effect_order(battle), row.runs));
      auto set_sources = [this, place = row.index](const std::optional<std::vector<std::string>>& names)
      {
         edit("Phase sources", [&] { turn::set_phase_sources(project(), place, names); });
      };
      std::optional<Node> usual;
      std::optional<Node> sources;
      std::optional<Node> each;

      if (row.run == turn::kBattlers)
      {
         usual = nodes::check("Sources: the effect order", !row.sources, [set_sources, all](bool is_on)
         {
            set_sources(is_on ? std::nullopt : std::optional(all));
         });
         sources = fields::ticks("Sources", all, row.runs,
                                 [set_sources](const std::vector<std::string>& names) { set_sources(names); })
                      .with({.enabled = row.sources.has_value()});
      }

      if (row.each)
      {
         each = fields::choice("Residual for", turns::phase_each(), *row.each,
                               [this, place = row.index](const std::string& wanted)
         {
            edit("Phase each", [&] { turn::set_phase_each(project(), place, wanted); });
         });
      }

      return nodes::column({
         fields::note(message(row.run.value_or("?"), ": ", row.run ? turn::note_of(*row.run) : "")),
         usual,
         sources,
         each,
      });
   }

   RowPart phases_;
   RowPart order_;
};

} // namespace

std::unique_ptr<BattlePanel> turn_panel(BattlePage& page)
{
   return std::make_unique<TurnPanel>(page);
}

} // namespace jasper::battle_edits::views
