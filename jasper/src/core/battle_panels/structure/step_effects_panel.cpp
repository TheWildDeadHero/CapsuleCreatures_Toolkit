/// @file
/// The Step effects panel: what happens to the party while walking.
#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/field_actions.h"
#include "battles/structure/named_list.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/field_compiler.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

namespace rules = battles::field_compiler;

constexpr const char* kSet = "Set step effect";
constexpr const char* kNote =
   "Every N steps of the walker a step effect runs the `on steps` handlers on each party member: the game's global "
   "rules, then the member's status, passive and held item (`field.step_effect == NAME` tells the effects apart). The "
   "logic is the rule: hit points through the member's resource (holder.resource(hp) -= 1), a role growing, a counter "
   "running down. The damage rule decides a member the run took to 0. The counter is a permanent script variable, so "
   "the save image holds it (record the save shapes when the list changes: script save-shapes).";

EntryActions effect_actions()
{
   return {
      .names = [](const BattleProject& battle) { return step_effects::list().names(battle); },
      .add = [](BattleProject& battle, const std::string& name) { step_effects::add(battle, name); },
      .rename = [](BattleProject& battle, const std::string& old, const std::string& name)
      {
         step_effects::rename(battle, old, name);
      },
      .remove = step_effects::remove,
      .move = [](BattleProject& battle, const std::string& name, int by)
      {
         step_effects::list().move(battle, name, by);
      },
   };
}

class StepEffectsPanel : public BattlePanel
{
public:
   explicit StepEffectsPanel(BattlePage& page)
      : BattlePanel(page, rules::kSteps, "Step effects"), effects_(*this, "step effect", effect_actions()),
        handlers_(*this, "step handlers")
   {
   }

   bool pick(const std::string& name) override
   {
      effects_.pick(name);
      refresh();
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({fields::note(kNote), effects_.beside(battle, [&](const std::string& name)
      {
         return form(battle, name);
      }, logic(battle))}).with({.fills = true});
   }

private:
   Node form(const BattleProject& battle, const std::string& name)
   {
      std::vector<StepEffectRow> rows = step_effects::rows(battle);
      const StepEffectRow& row = at(rows, index_of(mapped(rows, &StepEffectRow::name), name));
      std::vector<std::string> messages = step_effects::message_choices(battle);
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         nodes::text("Label", row.label, [this, name](const std::string& text)
         {
            edit(kSet, [&] { step_effects::list().set_label(project(), name, trimmed(text), rules::kMaxLabel); });
         }),
         fields::row({
            nodes::number("Runs every (steps)", row.every, 1, battles::kU8Max, [this, name](int64_t every)
            {
               edit(kSet, [&] { step_effects::set_every(project(), name, every); });
            }),
            fields::choice("At 0 hit points", rules::damage_rules(), row.damage, [this, name](const std::string& rule)
            {
               edit(kSet, [&] { step_effects::set_damage(project(), name, rule); });
            }),
         }),
         fields::row(mapped(rules::step_moments(), [&](const std::string& moment)
         {
            const std::string* now = row.messages.find(moment);
            return fields::optional_choice("Message: " + moment, messages,
                                           now != nullptr ? std::optional(*now) : std::nullopt,
                                           [this, name, moment](const std::optional<std::string>& key)
            {
               edit(kSet, [&] { step_effects::set_message(project(), name, moment, key); });
            });
         })),
         nodes::row({fields::optional_choice("Script after a run", field_actions::script_names(battle),
                                             row.script.empty() ? std::nullopt : std::optional(row.script),
                                             [this, name](const std::optional<std::string>& script)
         {
            edit(kSet, [&] { step_effects::set_script(project(), name, script); });
         })}),
         nodes::label(message("Counter: variable ", row.variable, " (0 to ", std::max<int64_t>(row.every, 1) - 1,
                              "); the script reads ", rules::kStepMember, " and ", rules::kStepOutcome)),
         fields::note(message(name, " is used by: ", row.users.empty() ? "nothing" : join(row.users, ", "))),
         logic(battle),
      });
   }

   Node logic(const BattleProject& battle)
   {
      std::vector<HandlerUse> uses;

      try
      {
         uses = step_effects::handlers(battle);
      }
      catch (const StudioError& error)
      {
         return nodes::label(error.what(), TextStyle::Error);
      }

      RowActions actions;
      actions.more = [this, uses](std::optional<int> row)
      {
         std::string owner = row ? message(at(uses, *row).kind, ":", at(uses, *row).name) : "";
         return std::vector<Node>{nodes::button("Logic", [this, owner] { page().open_logic(owner); })
                                     .with({.tip = "Show the selected owner on Logic > Effects",
                                            .enabled = row.has_value()})};
      };
      return nodes::column({
         nodes::label("Logic running on steps, in the engine's order"),
         handlers_.node({{.title = "Owner"}, {.title = "Source"}}, mapped(uses, [](const HandlerUse& one)
         {
            return Cells{{message(one.kind, " ", one.name)}, {one.file}};
         }), actions),
      });
   }

   EntryPart effects_;
   RowPart handlers_;
};

} // namespace

std::unique_ptr<BattlePanel> step_effects_panel(BattlePage& page)
{
   return std::make_unique<StepEffectsPanel>(page);
}

} // namespace jasper::battle_edits::views
