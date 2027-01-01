/// @file
/// The Encounter rules panel: who leads, and the logic a meeting runs.
#include <cctype>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/encounter_rules.h"
#include "collections.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "When the walker meets a creature, the global rules run their `on encounter` handlers, then the lead's passive and "
   "held item (before the pick: the rate, the level range, a bias, a skip); after the pick `on encounter_made` may "
   "re-roll or block it. The ruleset's encounter_rate and encounter_level pipelines turn the result into the odds and "
   "the level.";

/// How a rule is shown.
struct RuleTexts
{
   const char* key;
   const char* title;
   const char* label;
   const char* tip;         ///< What it is without a text, and an example.
   const char* clear_tip;
};

constexpr RuleTexts kLeadRule = {
   .key = encounter_rules::kWhen,
   .title = "Leads when",
   .label = "Lead rule",
   .tip = "Empty: the first member that can battle leads. E.g. level >= 5",
   .clear_tip = "The first member that can battle leads",
};

constexpr RuleTexts kHookRule = {
   .key = encounter_rules::kHookWhen,
   .title = "Hooks' member when",
   .label = "Hooks' member rule",
   .tip = "Empty: the lead's passive and held item run the hooks. E.g. 1 for the first slot even when fainted",
   .clear_tip = "The lead runs them",
};

/// Who of a party would lead, in words.
std::string lead_text(const BattleProject& battle, const std::optional<std::string>& party)
{
   if (!party)
   {
      return "(no parties)";
   }

   try
   {
      const json::Array* members = battle_entries::entry(battle, battle_kinds::kParties, *party).array("members");
      auto member = [&](int place)
      {
         const json::Object* one = members != nullptr && place < count_of(*members)
                                      ? (*members)[static_cast<size_t>(place)].object() : nullptr;
         return message("member ", place, " (", one != nullptr ? one->text_or("species", "") : "", ")");
      };
      std::optional<int> lead = encounter_rules::lead_preview(battle, *party, false);
      std::optional<int> hooks = encounter_rules::lead_preview(battle, *party, true);
      std::string text = lead ? member(*lead) + " leads" : "nobody leads";
      return hooks == lead ? text
             : hooks       ? message(text, "; ", member(*hooks), " runs the hooks")
                           : text + "; nobody runs the hooks";
   }
   catch (const StudioError& error)
   {
      return message("(no preview: ", error.what(), ")");
   }
}

class EncounterRulesPanel : public BattlePanel
{
public:
   explicit EncounterRulesPanel(BattlePage& page)
      : BattlePanel(page, "encounter_rules", "Encounter rules"), handlers_(*this, "encounter logic")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<std::string> parties = battle.names(battle_kinds::kParties);

      if (!party_ || !contains(parties, *party_))
      {
         party_ = parties.empty() ? std::nullopt : std::optional(parties.front());
      }

      return fields::page({
         fields::note(kNote),
         fields::group("Lead", {
            nodes::label(message("Leads: ", encounter_rules::describe(battle, encounter_rules::kWhen),
                                 " (its level and the global rules); passive and held item: ",
                                 encounter_rules::describe(battle, encounter_rules::kHookWhen))),
            rule(battle, kLeadRule),
            rule(battle, kHookRule),
            fields::row({
               fields::choice("Preview with", parties, party_, [this](const std::string& name)
               {
                  party_ = name;
                  refresh();
               }),
               nodes::label(lead_text(battle, party_)).with({.key = "lead"}),
            }),
         }),
         nodes::label("Pipelines: " + names_joined(encounter_rules::pipelines_stated(battle), [](const auto& one)
         {
            return message(one.first, " (", one.second ? "the ruleset" : "engine default", ")");
         })),
         nodes::label("Logic running the encounter hooks, in run order"),
         logic(battle),
      });
   }

private:
   Node rule(const BattleProject& battle, const RuleTexts& texts)
   {
      std::string now = encounter_rules::rule(battle, texts.key).value_or("");
      return nodes::row({
         fields::expression(texts.title, now, [this, texts](const std::string& text)
         {
            edit(texts.label, [&] { encounter_rules::set_rule(project(), texts.key, text); });
         }).with({.tip = texts.tip, .fills = true}),
         nodes::button("Clear", [this, texts]
         {
            edit("Clear " + lowered(texts.label), [&] { encounter_rules::set_rule(project(), texts.key, ""); });
         }).with({.key = message("clear ", texts.key), .tip = texts.clear_tip, .enabled = !now.empty()}),
      });
   }

   Node logic(const BattleProject& battle)
   {
      std::vector<HandlerUse> uses;

      try
      {
         uses = encounter_rules::handlers(battle);
      }
      catch (const StudioError& error)
      {
         return nodes::label(error.what(), TextStyle::Error);
      }

      RowActions actions;
      actions.add_text = "Add global rule";
      actions.add = [this]
      {
         ask_name("Add global rule", "", [this](const std::string& name)
         {
            edit("Add global rule", [&] { encounter_rules::add_global_rule(project(), name); });
         });
      };
      actions.more = [this, uses](std::optional<int> row)
      {
         std::string owner = row ? message(at(uses, *row).kind, ":", at(uses, *row).name) : "";
         return std::vector<Node>{nodes::button("Logic", [this, owner] { page().open_logic(owner); })
                                     .with({.tip = "Show the selected owner on Logic > Effects",
                                            .enabled = row.has_value()})};
      };
      return handlers_.node({{.title = "Owner"}, {.title = "Hook"}, {.title = "Source"}},
                            mapped(uses, [](const HandlerUse& one)
      {
         return Cells{{message(one.kind, " ", one.name)}, {"on " + one.hook}, {one.file}};
      }), actions);
   }

   RowPart handlers_;
   std::optional<std::string> party_;
};

} // namespace

std::unique_ptr<BattlePanel> encounter_rules_panel(BattlePage& page)
{
   return std::make_unique<EncounterRulesPanel>(page);
}

} // namespace jasper::battle_edits::views
