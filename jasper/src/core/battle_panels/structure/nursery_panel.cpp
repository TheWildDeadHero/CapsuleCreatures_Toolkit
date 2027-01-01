/// @file
/// The Nursery panel: eggs, the places that keep creatures, and who refuses eggs.
#include <algorithm>
#include <array>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "battles/previews/party_previews.h"
#include "battles/structure/field_actions.h"
#include "battles/structure/named_list.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/record.h"
#include "battles/structure/species_fields.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/nursery_compiler.h"
#include "compilers/rulesets/ruleset_limits.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using battles::NurseryCompiler;

constexpr float kRefusalsWidth = 42;   ///< In characters.
constexpr const char* kNote =
   "An egg is an ordinary record with its egg role set and a hatch counter role holding the steps left; a method "
   "delivering eggs seeds the counter with the species' hatch cycles times its steps a cycle. Each run of the egg step "
   "effect takes its steps off every egg in the party (the `hatch` hook may change that) and an egg at 0 hatches, "
   "running the hatch script. A nursery holds records its method (kind nursery) checks on each run of the check step "
   "effect; scripts name one with `in NAME`, and mean the first one without it. Every system that uses records refuses "
   "eggs unless its flag below allows them.";

/// The gained levels the fee is shown for.
constexpr std::array<int64_t, 3> kFeeLevels = {1, 5, 10};

/// How one thing eggs need is chosen.
struct EggChoice
{
   const char* key;
   const char* label;
   bool is_optional;
   std::vector<std::string> (*names)(const BattleProject&);
};

const std::vector<EggChoice>& egg_choices()
{
   static const std::vector<EggChoice> kChoices = {
      {"role", "Egg role", false, nurseries::role_choices},
      {"counter", "Hatch counter", false, nurseries::role_choices},
      {"cycles_field", "Hatch cycles field", false, species_fields::names},
      {"step_effect", "Egg cycle (step effect)", false,
       [](const BattleProject& battle) { return step_effects::list().names(battle); }},
      {"hatch_script", "Hatch script", true, field_actions::script_names},
      {"sprite_field", "Egg look field", true, species_fields::names},
   };
   return kChoices;
}

EntryActions nursery_actions()
{
   return {
      .names = nurseries::names,
      .tip = [](const BattleProject&, const std::string&)
      {
         return std::string("Scripts that name no nursery mean the first");
      },
      .add = [](BattleProject& battle, const std::string& name)
      {
         nurseries::add(battle, name, nurseries::nursery_defaults(battle));
      },
      .rename = [](BattleProject& battle, const std::string& old, const std::string& name)
      {
         nurseries::rename(battle, old, name);
      },
      .remove = nurseries::remove,
      .move = nurseries::move,
   };
}

std::string fee_text(const BattleProject& battle, const NurseryRow& row)
{
   if (!row.fee)
   {
      return "Taking a record back is free.";
   }

   std::vector<std::string> species = names(battle.battle().data(), battle_kinds::kSpecies);
   std::optional<std::string> first = species.empty() ? std::nullopt : std::optional(species.front());
   std::shared_ptr<const battles::BattleInfo> compiled = battle.compile().battle;
   std::string fees = names_joined(kFeeLevels, [&](int64_t gained)
   {
      std::string fee = compiled == nullptr
                           ? "?"
                           : std::to_string(party_previews::fee_of(*compiled, row.name, {
                                .level = gained + 1,
                                .gained = gained,
                                .count = std::max<int64_t>(1, row.slots),
                                .species = first,
                             }));
      return message(gained, " levels gained: ", fee);
   });
   return message("Fee", !row.fee_value.empty() && first ? message(" (", *first, ")") : "", ": ", fees);
}

class NurseryPanel : public BattlePanel
{
public:
   explicit NurseryPanel(BattlePage& page)
      : BattlePanel(page, "nursery", "Nursery"), nurseries_(*this, "nursery", nursery_actions())
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({
         fields::note(kNote),
         nodes::split(true, {
            nodes::column({nodes::scroll(eggs(battle)).with({.fills = true}), nursery_box(battle)})
               .with({.fills = true}),
            nodes::scroll(refusals(battle)).with({.key = "refusals", .fills = true, .width = kRefusalsWidth}),
         }).with({.fills = true}),
      }).with({.fills = true});
   }

private:
   Node eggs(const BattleProject& battle)
   {
      std::optional<OrderedMap<std::string>> row = nurseries::egg_row(battle);
      return fields::group("Eggs", {
         nodes::check("The game has eggs", row.has_value(), [this](bool is_on)
         {
            edit(is_on ? "Eggs" : "No eggs", [&]
            {
               if (is_on)
               {
                  nurseries::enable_eggs(project(), nurseries::egg_defaults(project()));
               }
               else
               {
                  nurseries::disable_eggs(project());
               }
            });
         }),
         row ? egg_form(battle, *row) : nodes::label("No eggs: no method may deliver eggs."),
      });
   }

   Node egg_form(const BattleProject& battle, const OrderedMap<std::string>& row)
   {
      auto set = [this](const std::string& key)
      {
         return [this, key](const std::optional<std::string>& value)
         {
            edit("Eggs " + key, [&] { nurseries::set_egg(project(), key, value); });
         };
      };
      auto value_of = [&](const char* key)
      {
         const std::string* value = row.find(key);
         return value != nullptr ? *value : std::string();
      };
      std::vector<Node> parts;

      for (const EggChoice& one : egg_choices())
      {
         std::string value = value_of(one.key);
         std::vector<std::string> names = one.names(battle);
         parts.push_back(nodes::row({
            one.is_optional ? fields::optional_choice(one.label, names,
                                                      value.empty() ? std::nullopt : std::optional(value), set(one.key))
                            : fields::choice(one.label, names, value, set(one.key)),
         }));
      }

      std::string methods = names_joined(nurseries::egg_methods(battle), [](const auto& one)
      {
         return message(one.first, " (", one.second, " steps a cycle)");
      });
      parts.push_back(nodes::text("Egg name", value_of("name"), set("name")));
      parts.push_back(nodes::text("Egg sprite", value_of("sprite"), set("sprite"))
                         .with({.tip = "sprite:NAME (empty: the game draws eggs)"}));
      parts.push_back(nodes::label(message("Methods delivering eggs: ", methods.empty() ? "none" : methods,
                                           ". The counter holds up to ", record::role_max(battle, value_of("counter")),
                                           " steps; the hatch script reads ", NurseryCompiler::kEggMember,
                                           " (the egg's party slot).")));
      return nodes::column(parts);
   }

   Node nursery_box(const BattleProject& battle)
   {
      bool is_on = !nurseries::all(battle).empty();
      std::optional<Node> entries;

      if (is_on)
      {
         entries = nurseries_.beside(battle, [&](const std::string& name) { return nursery_form(battle, name); });
      }

      return nodes::column({
         nodes::label("Nurseries", TextStyle::Heading),
         nodes::check("The game has a nursery", is_on, [this](bool wanted)
         {
            edit(wanted ? "Nursery" : "No nursery", [&]
            {
               if (wanted)
               {
                  nurseries::enable(project(), nurseries::nursery_defaults(project()));
               }
               else
               {
                  nurseries::disable(project());
               }
            });
         }),
         entries,
      }).with({.key = "nurseries", .fills = true});
   }

   Node nursery_form(const BattleProject& battle, const std::string& name)
   {
      std::optional<NurseryRow> found = nurseries::row(battle, name);

      if (!found)
      {
         return nodes::label("There is no such nursery.");
      }

      const NurseryRow& row = *found;
      auto set = [this, name](const char* key)
      {
         return [this, name, key](const auto& value)
         {
            edit(message("Nursery ", key), [&] { nurseries::set(project(), key, json::Value(value), name); });
         };
      };
      std::string words = message(NurseryCompiler::kStay, ".ROLE, ", join(NurseryCompiler::stay_parts(), ", "),
                                  ", flag.NAME, var.NAME");
      auto own = [&](const char* label, const char* key, const std::string& value, bool is_on, const char* usual)
      {
         return fields::expression(label, value, set(key))
            .with({.tip = message("Empty: the ruleset's ", usual, ". Reads ", words), .enabled = is_on});
      };
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         fields::row({
            fields::choice("Method (kind nursery)", nurseries::method_choices(battle), row.method,
                           set(nurseries::kMethod)),
            fields::choice("Check (step effect)", step_effects::list().names(battle), row.check,
                           set(nurseries::kCheck)),
         }),
         fields::row({
            nodes::number("Slots", row.slots, 1, ruleset_limits::kMaxNurserySlots, set(nurseries::kSlots)),
            nodes::number("Odds out of", row.odds_scale, 1, battles::kU16Max, set(nurseries::kScale)),
         }),
         nodes::check("Held records gain experience per step", row.gain, set(nurseries::kGain)),
         own("Experience", nurseries::kGain, row.gain_value, row.gain, "nursery_gain (e.g. held.level / 10 + 1)"),
         nodes::check("Taking a record back costs", row.fee, set(nurseries::kFee)),
         own("Fee", nurseries::kFee, row.fee_value, row.fee, "nursery_fee (e.g. 100 * levels_gained + 50)"),
         nodes::label(fee_text(battle, row)).with({.key = "fee"}),
      });
   }

   Node refusals(const BattleProject& battle)
   {
      std::vector<EggRefusal> rows = nurseries::refusals(battle);
      TableNode table = {};
      table.columns = {{.title = "System"}, {.title = "Entry"}, {.title = "Takes eggs"}};
      table.rows = mapped(rows, [](const EggRefusal& one)
      {
         return Cells{{one.what}, {one.name}, box(one.is_allowed)};
      });
      table.tick = [this, rows](int row, int, bool is_on)
      {
         const EggRefusal& one = at(rows, row);
         edit("Egg refusal", [&] { nurseries::set_refusal(project(), one.system, one.name, is_on); });
      };
      return nodes::column({
         nodes::label("Egg refusals: a system takes eggs only when its flag says so"),
         Node{std::move(table)}.with({.key = "egg refusals"}),
         nodes::row({fields::choice("Transferred eggs (no egg role)", NurseryCompiler::transfer_rules(),
                                    nurseries::transfer_eggs(battle), [this](const std::string& rule)
         {
            edit("Egg transfer rule", [&] { nurseries::set_transfer_eggs(project(), rule); });
         })}),
      });
   }

   EntryPart nurseries_;
};

} // namespace

std::unique_ptr<BattlePanel> nursery_panel(BattlePage& page)
{
   return std::make_unique<NurseryPanel>(page);
}

} // namespace jasper::battle_edits::views
