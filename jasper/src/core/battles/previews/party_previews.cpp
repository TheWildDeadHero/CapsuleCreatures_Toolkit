/// @file
/// See party_previews.h.
#include "battles/previews/party_previews.h"

#include <algorithm>

#include "battles/previews/combine_values.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/nursery_compiler.h"
#include "compilers/rulesets/ruleset_binder.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battle_edits::party_previews
{

namespace
{

using battles::BattleInfo;
using battles::NurseryCompiler;
using battles::NurseryInfo;

const NurseryInfo* find(const BattleInfo& battle, const std::optional<std::string>& name)
{
   int found = place_of_first(battle.combine.nurseries,
                              [&](const NurseryInfo& one) { return !name || one.name == *name; });
   return found >= 0 ? &at(battle.combine.nurseries, found) : nullptr;
}

/// The value of a nursery's own expression.
int64_t own_value(const BattleInfo& battle, int expression, const Stay& stay, int64_t top)
{
   std::vector<json::Object> records;

   if (stay.species)
   {
      records.push_back(json::Object{{"species", *stay.species}, {"level", stay.level}});
   }

   Values values = combine_values::of_inputs(battle, {NurseryCompiler::kStay}, {0}, records);
   const std::vector<std::string>& parts = NurseryCompiler::stay_parts();
   std::vector<int64_t> numbers = {stay.level, stay.gained, stay.count, stay.slot};

   for (size_t i = 0; i < std::min(parts.size(), numbers.size()); i++)
   {
      values[parts[i]] = numbers[i];
   }

   return std::clamp<int64_t>(combine_values::value_of(battle, expression, values), 0, top);
}

} // namespace

int64_t fee_of(const BattleInfo& battle, const std::optional<std::string>& nursery, const Stay& stay)
{
   const NurseryInfo* one = find(battle, nursery);

   if (one == nullptr || !one->charges)
   {
      return 0;
   }

   if (one->fee != battles::kNone16)
   {
      return own_value(battle, one->fee, stay, ruleset_limits::kCombineValueMax);
   }

   Values inputs = {{"levels_gained", stay.gained}, {"level", stay.level}, {"count", stay.count}};
   return ruleset_binder::run(battle.pipelines, "nursery_fee", inputs).outputs.at("fee");
}

int64_t gain_of(const BattleInfo& battle, const std::optional<std::string>& nursery, const Stay& stay)
{
   const NurseryInfo* one = find(battle, nursery);

   if (one == nullptr || !one->gains)
   {
      return 0;
   }

   if (one->gain != battles::kNone16)
   {
      Stay now = stay;
      now.gained = 0;
      return own_value(battle, one->gain, now, ruleset_limits::kU16Max);
   }

   Values inputs = {{"level", stay.level}, {"slot", stay.slot}};
   return ruleset_binder::run(battle.pipelines, "nursery_gain", inputs).outputs.at("gain");
}

std::vector<std::pair<std::string, std::optional<int>>> users_of_actions(const BattleInfo& battle,
                                                                         const std::vector<json::Object>& party,
                                                                         const growth_values::GameValues& game)
{
   std::vector<std::pair<std::string, std::optional<int>>> found;

   for (const battles::FieldAction& action : battle.field.actions)
   {
      const battles::GrowthRule& rule = at(battle.growth_rules.rules, action.rule);
      int member = place_of_first(party, [&](const json::Object& one)
      {
         return rule.holds(growth_values::of(battle, *rule.scope, one,
                                             {.trigger = battles::field_compiler::kLeadTrigger, .game = game}));
      });
      found.emplace_back(action.name, member >= 0 ? std::optional(member) : std::nullopt);
   }

   return found;
}

} // namespace jasper::battle_edits::party_previews
