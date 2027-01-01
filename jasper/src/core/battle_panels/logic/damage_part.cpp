/// @file
/// See damage_part.h.
#include "battle_panels/logic/damage_part.h"

#include <algorithm>
#include <cstdint>
#include <map>

#include "battle_panels/fields.h"
#include "battles/structure/level_rules.h"
#include "battles/structure/record.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/turn_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kSpeciesFirst = "(species' first)";
constexpr const char* kSame = "the attacker's";
constexpr const char* kGene = "gene";
constexpr const char* kTraining = "training";
constexpr int64_t kUsualLevel = 50;
constexpr int64_t kMaxRoll = 255;

/// The defender has the attacker's level.
constexpr int64_t kSameLevel = 0;

/// Forgets a name the battle doesn't have.
void fit_name(const std::vector<std::string>& names, std::optional<std::string>& value)
{
   if (value && !contains(names, *value))
   {
      value.reset();
   }
}

void fit_name(const std::vector<std::string>& names, std::string& value, size_t usual)
{
   if (!contains(names, value))
   {
      value = names[std::min(usual, names.size() - 1)];
   }
}

std::map<std::string, int64_t> inputs_of(const BattleProject& battle)
{
   std::map<std::string, int64_t> inputs;

   for (const auto& [name, most] : record::stat_inputs(battle))
   {
      inputs[name] = most;
   }

   return inputs;
}

int64_t most_of(const std::map<std::string, int64_t>& inputs, const char* name)
{
   auto found = inputs.find(name);
   return found != inputs.end() ? found->second : 0;
}

void fit_battler(const std::map<std::string, int64_t>& inputs, const battles::BattleInfo& compiled,
                 const Bounds& stages, BattlerChoice& one)
{
   fit_name(compiled.names["traits"], one.trait);
   fit_name(compiled.names["passives"], one.passive);
   fit_name(compiled.names["statuses"], one.status);
   fit_name(compiled.names["items"], one.item);

   std::vector<std::string> volatiles = compiled.names["volatiles"];
   std::vector<std::string> sides = compiled.names["side_conditions"];
   one.volatiles = kept(one.volatiles, [&](const std::string& name) { return contains(volatiles, name); });
   one.side_conditions = kept(one.side_conditions, [&](const std::string& name) { return contains(sides, name); });

   one.gene = std::min(one.gene, most_of(inputs, kGene));
   one.training = std::min(one.training, most_of(inputs, kTraining));
   one.stage = stages.clamp(one.stage);
}

} // namespace

DamagePart::DamagePart(BattlePanel& panel)
   : panel_(panel), hit_{.attacker = {.species = "", .level = kUsualLevel},
                         .defender = {.species = "", .level = kSameLevel}, .move = ""}
{
}

Node DamagePart::node(const BattleProject& battle)
{
   BattleProject::Compiled made = battle.compile();

   if (made.battle == nullptr)
   {
      return nodes::label("No result: " + made.problem.value_or(""), TextStyle::Error);
   }

   std::vector<std::string> moves = damage_traces::moves_of(*made.battle);

   if (made.battle->species.empty() || moves.empty())
   {
      return nodes::label("A hit needs a species and a move that does damage.");
   }

   fit(battle, *made.battle, moves);
   return nodes::column({choices(battle, *made.battle, moves), result(battle)});
}

void DamagePart::fit(const BattleProject& battle, const battles::BattleInfo& compiled,
                     const std::vector<std::string>& moves)
{
   std::vector<std::string> species = compiled.names["species"];
   std::map<std::string, int64_t> inputs = inputs_of(battle);
   int64_t most = level_rules::most(battle);
   fit_name(moves, hit_.move, 0);
   fit_name(species, hit_.attacker.species, 0);
   fit_name(species, hit_.defender.species, 1);
   fit_name(compiled.names["weathers"], hit_.weather);

   auto [offense, defense] = damage_traces::stages_of(compiled, hit_.move);
   fit_battler(inputs, compiled, offense, hit_.attacker);
   fit_battler(inputs, compiled, defense, hit_.defender);
   hit_.attacker.level = std::clamp<int64_t>(hit_.attacker.level, 1, most);
   hit_.defender.level = std::clamp<int64_t>(hit_.defender.level, kSameLevel, most);
}

Node DamagePart::number(const std::string& label, int64_t& kept, Bounds range) const
{
   return nodes::number(label, kept, range.low, range.high, [this, &kept](int64_t value)
   {
      kept = value;
      panel_.refresh();
   });
}

Node DamagePart::shared(const std::string& label, int64_t BattlerChoice::*kept, int64_t most)
{
   return nodes::number(label, hit_.attacker.*kept, 0, most, [this, kept](int64_t value)
   {
      hit_.attacker.*kept = value;
      hit_.defender.*kept = value;
      panel_.refresh();
   });
}

Node DamagePart::condition(const std::string& label, const std::vector<std::string>& names,
                           std::vector<std::string>& kept) const
{
   std::optional<std::string> now = kept.empty() ? std::nullopt : std::optional(kept.front());
   return fields::optional_choice(label, names, now, [this, &kept](const std::optional<std::string>& name)
   {
      kept = name ? std::vector{*name} : std::vector<std::string>();
      panel_.refresh();
   });
}

Node DamagePart::choices(const BattleProject& battle, const battles::BattleInfo& compiled,
                         const std::vector<std::string>& moves)
{
   std::string species = panel_.word("species");
   std::string level = panel_.word("level");
   const battles::BattleNames& names = compiled.names;
   BattlerChoice& attacker = hit_.attacker;
   BattlerChoice& defender = hit_.defender;
   std::vector<Node> parts = {
      fields::choice("Attacker " + species, names["species"], attacker.species, keep(attacker.species)),
      fields::choice("Defender " + species, names["species"], defender.species, keep(defender.species)),
      fields::choice(panel_.word("move"), moves, hit_.move, keep(hit_.move)),
      number(level, attacker.level, {1, level_rules::most(battle)}),
      fields::optional_number("Defender " + level,
                              defender.level == kSameLevel ? std::nullopt : std::optional(defender.level),
                              {.least = 1, .most = level_rules::most(battle), .usual = kSame},
                              [this](const std::optional<int64_t>& value)
      {
         hit_.defender.level = value.value_or(kSameLevel);
         panel_.refresh();
      }),
      number("Roll", hit_.roll, {0, kMaxRoll}),
      fields::optional_choice(panel_.word("weather"), names["weathers"], hit_.weather, keep(hit_.weather)),
      fields::optional_choice(panel_.word("status"), names["statuses"], attacker.status, keep(attacker.status)),
      fields::optional_choice(panel_.word("passive"), names["passives"], attacker.passive, keep(attacker.passive),
                              kSpeciesFirst),
      fields::optional_choice(panel_.word("item"), names["items"], attacker.item, keep(attacker.item)),
      fields::optional_choice(panel_.word("trait"), names["traits"], attacker.trait, keep(attacker.trait)),
      fields::optional_choice("Defender " + panel_.word("trait"), names["traits"], defender.trait,
                              keep(defender.trait)),
   };
   add_numbers(battle, compiled, parts);
   return fields::row(parts);
}

void DamagePart::add_numbers(const BattleProject& battle, const battles::BattleInfo& compiled,
                             std::vector<Node>& parts)
{
   std::map<std::string, int64_t> inputs = inputs_of(battle);
   const battles::BattleNames& names = compiled.names;
   auto [offense, defense] = damage_traces::stages_of(compiled, hit_.move);
   BattlerChoice& attacker = hit_.attacker;
   BattlerChoice& defender = hit_.defender;

   if (inputs.contains(kGene))
   {
      parts.push_back(shared(panel_.word("genes"), &BattlerChoice::gene, inputs[kGene]));
   }

   if (inputs.contains(kTraining))
   {
      parts.push_back(shared(panel_.word(kTraining), &BattlerChoice::training, inputs[kTraining]));
   }

   parts.push_back(number("HP %", attacker.hp_percent, {1, battles::kPercent}));
   parts.push_back(number("Offense stage", attacker.stage, offense));
   parts.push_back(number("Defense stage", defender.stage, defense));
   parts.push_back(condition("Attacker volatile", names["volatiles"], attacker.volatiles));
   parts.push_back(condition("Defender volatile", names["volatiles"], defender.volatiles));
   parts.push_back(condition("Attacker side", names["side_conditions"], attacker.side_conditions));
   parts.push_back(condition("Defender side", names["side_conditions"], defender.side_conditions));
   parts.push_back(nodes::number("Defender side battlers", defender.active, 1, battles::turn_compiler::kMaxPositions,
                                 [this](int64_t value)
   {
      hit_.defender.active = static_cast<int>(value);
      panel_.refresh();
   }));
   parts.push_back(nodes::check("Critical hit", hit_.is_critical, keep(hit_.is_critical)));
   parts.push_back(nodes::check("Spread", hit_.is_spread, keep(hit_.is_spread)));
}

Node DamagePart::result(const BattleProject& battle) const
{
   DamageTrace made;

   try
   {
      HitChoice tried = hit_;
      tried.defender.level = tried.defender.level == kSameLevel ? tried.attacker.level : tried.defender.level;
      made = damage_traces::of(battle, tried);
   }
   catch (const StudioError& error)
   {
      return nodes::label(message("No result: ", error.what()), TextStyle::Error).with({.key = "damage"});
   }

   std::string decided = made.decisive
      ? message(" (decisive type tier ", *made.decisive, ": no pipeline runs)") : std::string();
   std::string typed = made.hit_type != made.own_type
      ? message("; hits as ", made.hit_type, " (move_type point; its own type: ", made.own_type, ")") : std::string();
   std::string inputs = names_joined(made.inputs, [](const auto& one) { return message(one.first, " ", one.second); });
   return nodes::column({
      nodes::label(message("Damage ", made.damage, decided, typed), TextStyle::Heading).with({.key = "damage"}),
      fields::note("Inputs: " + inputs),
      nodes::table({"Step", "Variable", "Before", "Value", "What it does"}, mapped(made.steps, [](const ShownStep& one)
      {
         return std::vector<std::string>{std::to_string(one.index), one.variable,
                                         one.before ? std::to_string(*one.before) : "", std::to_string(one.value),
                                         one.text};
      })),
   });
}

} // namespace jasper::battle_edits::views
