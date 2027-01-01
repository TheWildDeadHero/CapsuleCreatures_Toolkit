/// @file
/// The Conditions panel: statuses, volatiles, weather and the field's conditions.
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/handlers_part.h"
#include "battle_panels/structure/condition_fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "battle_panels/texts_part.h"
#include "battles/structure/condition_kinds.h"
#include "battles/structure/conditions.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "A record keeps what the engine stores; its fields are templates the compiler turns into effect code (the record's "
   "own logic: Logic...). Texts take the placeholders their kind allows and {@term} words.";

EntryActions actions_of(const std::string& kind)
{
   return {
      .names = [kind](const BattleProject& battle) { return conditions::names(battle, kind); },
      .tip = [kind](const BattleProject& battle, const std::string& name)
      {
         return conditions::line_of(kind, conditions::record(battle, kind, name));
      },
      .add = [kind](BattleProject& battle, const std::string& name) { conditions::add(battle, kind, name); },
      .copy = [kind](BattleProject& battle, const std::string& name, const std::string& made)
      {
         conditions::add(battle, kind, made, name);
      },
      .rename = [kind](BattleProject& battle, const std::string& old, const std::string& name)
      {
         conditions::rename(battle, kind, old, name);
      },
      .remove = [kind](BattleProject& battle, const std::string& name) { conditions::remove(battle, kind, name); },
      .move = [kind](BattleProject& battle, const std::string& name, int by)
      {
         conditions::move(battle, kind, name, by);
      },
   };
}

Node budget(const BattleProject& battle)
{
   return fields::row(mapped(conditions::budget(battle), [](const ConditionBudget& one)
   {
      return fields::note_or_error(one.text(), one.used > one.most);
   }));
}

Node used_by(const BattleProject& battle, const std::string& kind, const std::string& name)
{
   std::string text;

   try
   {
      std::vector<std::string> users = conditions::users(battle, kind, name);
      text = "Named by: " + (users.empty() ? "nothing (no effect logic yet)" : join(users, ", "));
   }
   catch (const StudioError& error)
   {
      text = message("Named by: unknown while a source does not parse (", error.what(), ")");
   }

   std::vector<std::string> scenarios = conditions::bench_users(battle, kind, name);
   return fields::note(scenarios.empty() ? text : message(text, "\nBench scenarios: ", join(scenarios, ", ")));
}

/// What the panel keeps for one kind of condition.
struct KindParts
{
   EntryPart entries;
   HandlersPart handlers;
};

class ConditionsPanel : public BattlePanel
{
public:
   explicit ConditionsPanel(BattlePage& page)
      : BattlePanel(page, "conditions", "Conditions"), texts_(*this, "condition texts")
   {
      for (const ConditionKind& one : condition_kinds::all())
      {
         kinds_.try_emplace(one.name, KindParts{{*this, replaced(one.name, "_", " "), actions_of(one.name)},
                                                {*this, one.list}});
      }
   }

   /// @param name  its kind and its name, with a colon between
   bool pick(const std::string& name) override
   {
      auto [kind, condition] = split_once(name, ':');
      auto found = kinds_.find(kind);

      if (found == kinds_.end())
      {
         return false;
      }

      kind_ = kind;
      found->second.entries.pick(condition);
      refresh();
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<TabsNode::Tab> tabs = mapped(condition_kinds::all(), [&](const ConditionKind& one)
      {
         return TabsNode::Tab{one.name, title_of(one.name)};
      });
      Node shown = kinds_.at(kind_).entries.beside(battle, [&](const std::string& name) { return form(battle, name); });
      return nodes::column({
         fields::note(kNote),
         budget(battle),
         nodes::tabs(std::move(tabs), kind_, shown.with({.key = kind_}), keeps(kind_))
            .with({.key = "kinds", .fills = true}),
      }).with({.fills = true});
   }

private:
   std::string title_of(const std::string& kind) const
   {
      return kind == condition_kinds::kStatus || kind == condition_kinds::kWeather ? word(kind, true)
             : kind == condition_kinds::kVolatile                                  ? "Volatiles"
             : kind == condition_kinds::kSide                                      ? "Side conditions"
                                                                                   : "Field conditions";
   }

   Node form(const BattleProject& battle, const std::string& name)
   {
      std::string kind = kind_;
      const ConditionKind& info = condition_kinds::of(kind);
      TextsActions texts = {
         .set = [this, kind, name](const std::string& slot, const std::optional<std::string>& text, bool is_message)
         {
            edit("Condition text", [&] { conditions::set_text(project(), kind, name, slot, text, is_message); });
         },
         .problem = [this, kind](const std::string& text) { return conditions::text_problem(project(), kind, text); },
         .messages = step_effects::message_choices(battle),
         .is_fixed = info.has_slots,
         .offers = info.slots,
      };
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         used_by(battle, kind, name),
         nodes::row({nodes::button("Logic", [this, kind, name] { page().open_logic(kind + ":" + name); })
                        .with({.tip = "Show its .ceffect logic on Logic > Effects"})}),
         condition_fields::node(*this, battle, kind, name),
         nodes::label("Texts", TextStyle::Heading),
         texts_.node(conditions::texts_of(battle, kind, name), texts),
         kinds_.at(kind).handlers.node(battle, name),
      });
   }

   std::map<std::string, KindParts> kinds_;
   TextsPart texts_;
   std::string kind_ = condition_kinds::kStatus;
};

} // namespace

std::unique_ptr<BattlePanel> conditions_panel(BattlePage& page)
{
   return std::make_unique<ConditionsPanel>(page);
}

} // namespace jasper::battle_edits::views
