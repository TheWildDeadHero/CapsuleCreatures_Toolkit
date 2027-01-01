/// @file
/// See pipeline_binder.h.
#include "compilers/battles/pipeline_binder.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/rulesets/ruleset_binder.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battles::pipeline_binder
{

namespace
{

using Stats = std::vector<StatInfo>;
using Places = std::vector<int>;

constexpr Bounds kZero = {0, 0};
constexpr Bounds kOne = {1, 1};
constexpr const char* kSpeed = "speed";

Bounds around(const std::vector<int64_t>& values, const Bounds& missing)
{
   return values.empty() ? missing : Bounds::around(values);
}

/// @return what some stats reach together
Bounds stat_values(const Stats& stats, const Places& which)
{
   std::vector<int64_t> values;

   for (int i : which)
   {
      Bounds bounds = at(stats, i).bounds.value();
      values.push_back(bounds.low);
      values.push_back(bounds.high);
   }

   return around(values, kOne);
}

Bounds stage_ids(const Stats& stats, const Places& which)
{
   return around(mapped(which, [&](int i) { return int64_t{at(stats, i).stage}; }), {kNone8, kNone8});
}

Ranges damage(const Stats& stats, const std::vector<CategoryInfo>& categories, const Bounds& power)
{
   Places offenses = mapped(categories, &CategoryInfo::offense);
   Places defenses = mapped(categories, &CategoryInfo::defense);
   return {
      {"move_power", power},
      {"offense_raw", stat_values(stats, offenses)},
      {"defense_raw", stat_values(stats, defenses)},
      {"offense_stage_id", stage_ids(stats, offenses)},
      {"defense_stage_id", stage_ids(stats, defenses)},
   };
}

std::map<std::string, Ranges> inputs_of(const BattleInfo& battle, int fewest_records)
{
   const Stats& stats = battle.stats;
   std::vector<int64_t> powers;
   std::vector<int64_t> crit_stages;
   std::vector<int64_t> accuracies;

   for (const MoveInfo& move : battle.moves)
   {
      if (move.formula)
      {
         powers.push_back(move.power);
         crit_stages.push_back(move.crit_stage);
      }

      if (move.accuracy != 0)
      {
         accuracies.push_back(move.accuracy);
      }
   }

   std::vector<CategoryInfo> damaging = kept(battle.categories, [](const CategoryInfo& category)
   {
      return category.is_damaging();
   });
   CategoryInfo self_hit = at(battle.categories, battle.rules.self_hit_category);
   int order = place_of_first(stats, [](const StatInfo& stat) { return stat.order; });
   auto odds_stat = std::ranges::find_if(stats, &StatInfo::odds);
   Bounds odds = odds_stat != stats.end() ? odds_stat->bounds.value_or(kZero) : kZero;
   Bounds counts = {fewest_records, ruleset_limits::kMaxCombineCount};
   return {
      {"damage", damage(stats, damaging, around(powers, kOne))},
      {"self_hit", damage(stats, {self_hit}, {battle.rules.self_hit_power, battle.rules.self_hit_power})},
      {kSpeed, {{"speed_raw", at(stats, order).bounds.value()}, {"speed_stage_id", stage_ids(stats, {order})}}},
      {"accuracy", {{"move_accuracy", around(accuracies, kOne)}}},
      {"crit", {{"move_crit_stage", around(crit_stages, kZero)}}},
      {"effect_odds", {{"user_stat", odds}, {"target_stat", odds}}},
      {"recruit_odds", {{"recruit_rate", battle.recruit ? battle.recruit->rate_range : kZero},
                        {"status_bonus", battle.recruit ? battle.recruit->bonus_range() : kZero}}},
      {"combine_odds", {{"count", counts}}},
      {"combine_fee", {{"count", counts}}},
   };
}

PipelineBattle numbers_of(const BattleInfo& battle, int fewest_records)
{
   auto index = [](int stage) { return stage == kNone8 ? std::nullopt : std::optional(static_cast<size_t>(stage)); };
   auto stage = [&](const std::string& kind) { return stat_compiler::stage_of_kind(battle.stages, kind); };
   int crit = stage("crit");
   PipelineBattle made;
   made.stat_cap = battle.rules.stat_cap;
   made.level_max = battle.rules.level_max;
   made.stages = mapped(battle.stages, &StageInfo::scale);
   made.stat_stage = index(stat_compiler::shared_stat_stage(battle.stages));
   made.accuracy_stage = index(stage("accuracy"));
   made.evasion_stage = index(stage("evasion"));
   made.crit_stage = crit != kNone8 && at(battle.stages, crit).scale.odds ? index(crit) : std::nullopt;
   made.chart = battle.chart.scale();
   made.inputs = inputs_of(battle, fewest_records);
   return made;
}

} // namespace

BoundRuleset bind(const BattleInfo& battle, int fewest_records)
{
   const std::string& where = battle.ruleset_name;
   BoundRuleset bound = ruleset_binder::bind(battle.ruleset, numbers_of(battle, fewest_records), where);
   Bounds speed = bound.pipelines.at(kSpeed).ranges.at(kSpeed);

   for (const char* key : {kSpeed, "foe_speed"})
   {
      auto have = battle.ruleset.inputs.find(key);
      bool is_known = have != battle.ruleset.inputs.end();

      if (!is_known || !have->second.holds(speed))
      {
         refuse(where, ": input ", quote(key), " must cover ", speed.text(),
                " (the speed pipeline's output, which escape_odds is given)",
                is_known ? "; it declares " + have->second.text() : std::string());
      }
   }

   return bound;
}

} // namespace jasper::battles::pipeline_binder
