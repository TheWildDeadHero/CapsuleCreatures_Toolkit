/// @file
/// The Field actions panel: moves used outside battle.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "battles/previews/party_previews.h"
#include "battles/structure/field_actions.h"
#include "battles/structure/named_list.h"
#include "battles/structure/nurseries.h"
#include "collections.h"
#include "compilers/battles/field_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

namespace rules = battles::field_compiler;

constexpr const char* kSet = "Set field action";
constexpr const char* kAdd = "Add field action";
constexpr const char* kLineBreak = "\\n";   ///< How a line's end is typed.
constexpr const char* kNote =
   "A field action is a move used outside battle. When the walker faces its target (water, a bush) the first party "
   "member its requirement holds for uses it: it asks first if it asks, then runs its script (the member's party slot "
   "in field_action_member). Menu actions (a map tag, or none) are used from the party menu. Requirements read the "
   "member (level, knows.MOVE, passive == passive.NAME, species.FIELD) and the game state (flag.NAME, var.NAME: a "
   "badge, a story step).";

/// Who of a party can take each action, a line each.
std::string users_text(const BattleProject& battle, const std::optional<std::string>& party)
{
   if (!party)
   {
      return "(no parties)";
   }

   BattleProject::Compiled compiled = battle.compile();

   if (compiled.battle == nullptr)
   {
      return message("(no preview: ", compiled.problem.value_or(""), ")");
   }

   std::vector<json::Object> records = field_actions::party_records(battle, *party);
   std::vector<std::string> lines = mapped(party_previews::users_of_actions(*compiled.battle, records),
                                           [&](const auto& one)
   {
      return message(one.first, ": ", !one.second ? "nobody"
                                                  : message("member ", *one.second, " (",
                                                            fields::shown(at(records, *one.second).get("species")),
                                                            ")"));
   });
   return lines.empty() ? "(no field actions)" : join(lines, "\n");
}

class FieldActionsPanel : public BattlePanel
{
public:
   explicit FieldActionsPanel(BattlePage& page)
      : BattlePanel(page, rules::kActions, "Field actions"), actions_(*this, "field action", entry_actions_of(*this))
   {
   }

   bool pick(const std::string& name) override
   {
      actions_.pick(name);
      refresh();
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({fields::note(kNote), actions_.beside(battle, [&](const std::string& name)
      {
         return form(battle, name);
      })}).with({.fills = true});
   }

private:
   static EntryActions entry_actions_of(FieldActionsPanel& panel)
   {
      return {
         .names = [](const BattleProject& battle) { return field_actions::list().names(battle); },
         .ask_add = [&panel] { panel.start_new(); },
         .rename = [](BattleProject& battle, const std::string& old, const std::string& name)
         {
            field_actions::rename(battle, old, name);
         },
         .remove = [](BattleProject& battle, const std::string& name) { field_actions::list().remove(battle, name); },
         .move = [](BattleProject& battle, const std::string& name, int by)
         {
            field_actions::list().move(battle, name, by);
         },
      };
   }

   void start_new()
   {
      ask_name(kAdd, "", [this](const std::string& name)
      {
         auto add = [this, name](const std::string& script)
         {
            if (edit(kAdd, [&] { field_actions::add(project(), name, script); }))
            {
               pick(name);
            }
         };
         std::vector<std::string> scripts = field_actions::script_names(project());

         if (scripts.empty())
         {
            ask_name(kAdd, "", add, "Script it runs");
         }
         else
         {
            ask_one(kAdd, "Script it runs", scripts, add);
         }
      }, "Name (lower case)");
   }

   Node form(const BattleProject& battle, const std::string& name)
   {
      std::vector<FieldActionRow> rows = field_actions::rows(battle);
      const FieldActionRow& row = at(rows, index_of(mapped(rows, &FieldActionRow::name), name));

      if (checked_for_ != name)
      {
         checked_for_ = name;
         verdict_ = std::nullopt;
         target_kind_ = std::nullopt;
      }

      bool takes_eggs = !kept(nurseries::refusals(battle), [&](const EggRefusal& one)
      {
         return one.system == rules::kActions && one.name == name && one.is_allowed;
      }).empty();
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         nodes::text("Label", row.label, [this, name](const std::string& text)
         {
            edit(kSet, [&] { field_actions::list().set_label(project(), name, trimmed(text), rules::kMaxLabel); });
         }),
         requirement(battle, row),
         target(battle, row),
         nodes::check("Asks first (yes / no), then runs the script", row.asks, [this, name](bool is_on)
         {
            edit(kSet, [&] { field_actions::set_ask(project(), name, is_on); });
         }),
         nodes::check("Eggs may use it", takes_eggs, [this, name](bool is_on)
         {
            edit(kSet, [&] { nurseries::set_refusal(project(), rules::kActions, name, is_on); });
         }),
         nodes::text("Question", replaced(row.prompt, "\n", kLineBreak), [this, name](const std::string& text)
         {
            edit(kSet, [&] { field_actions::set_prompt(project(), name, replaced(text, kLineBreak, "\n")); });
         }).with({.enabled = row.asks}),
         nodes::text_or_pick("Runs", row.script, field_actions::script_names(battle),
                             [this, name](const std::string& text)
         {
            edit(kSet, [&] { field_actions::set_script(project(), name, trimmed(text)); });
         }),
         nodes::label(message("Script names: member variable ", rules::kMemberVariable,
                              row.ask_script.empty() ? "" : ", question script " + row.ask_script)),
         users(battle),
      });
   }

   Node requirement(const BattleProject& battle, const FieldActionRow& row)
   {
      std::optional<Node> verdict;

      if (verdict_)
      {
         verdict = fields::verdict(verdict_->empty() ? std::nullopt : verdict_, "The engine takes it.");
      }

      return nodes::column({
         fields::expression("Requires", row.requirement, [this, name = row.name](const std::string& text)
         {
            edit(kSet, [&] { field_actions::set_requires(project(), name, text); });
         }, field_actions::requirement_words(battle))
            .with({.tip = "Empty: any member. E.g. knows.tide_slam && flag.badge_1"}),
         nodes::row({nodes::button("Check", [this, row]
         {
            verdict_ = field_actions::problem_of(project(), row.name, row.requirement).value_or("");
            refresh();
         }).with({.tip = "The engine's checks; nothing changes"}), verdict}),
      });
   }

   Node target(const BattleProject& battle, const FieldActionRow& row)
   {
      std::string name = row.name;
      std::string kind = target_kind_.value_or(row.target);
      return fields::row({
         fields::choice("Used on", rules::targets(), kind, [this, name](const std::string& chosen)
         {
            target_kind_ = chosen;

            if (chosen == field_actions::kMenu)
            {
               target_kind_ = std::nullopt;
               edit(kSet, [&] { field_actions::set_target(project(), name, chosen, std::nullopt); });
            }

            refresh();
         }),
         nodes::text_or_pick("Name", kind == row.target ? row.target_name : "",
                             field_actions::target_choices(battle, kind), [this, name, kind](const std::string& text)
         {
            if (edit(kSet, [&] { field_actions::set_target(project(), name, kind, trimmed(text)); }))
            {
               target_kind_ = std::nullopt;
               refresh();
            }
         }).with({.enabled = kind != field_actions::kMenu}),
      });
   }

   Node users(const BattleProject& battle)
   {
      std::vector<std::string> parties = names(battle.battle().data(), battle_kinds::kParties);

      if (!party_ || !contains(parties, *party_))
      {
         party_ = parties.empty() ? std::nullopt : std::optional(parties.front());
      }

      return fields::group("Who uses each action (one of the battle's parties, no game state)", {
         nodes::row({fields::choice("Party", parties, party_, [this](const std::string& name)
         {
            party_ = name;
            refresh();
         })}),
         nodes::label(users_text(battle, party_)).with({.key = "users"}),
      });
   }

   EntryPart actions_;
   std::string checked_for_;                  ///< The action the last check was for.
   std::optional<std::string> verdict_;       ///< What it said; empty when all is well.
   std::optional<std::string> target_kind_;   ///< A chosen kind whose name isn't given yet.
   std::optional<std::string> party_;
};

} // namespace

std::unique_ptr<BattlePanel> field_actions_panel(BattlePage& page)
{
   return std::make_unique<FieldActionsPanel>(page);
}

} // namespace jasper::battle_edits::views
