/// @file
/// See damage_trace.h.
#include "battles/previews/damage_trace.h"

#include <deque>

#include "battles/entry_tools.h"
#include "battles/pipelines.h"
#include "battles/structure/level_rules.h"
#include "battles/structure/record.h"
#include "collections.h"
#include "compilers/rulesets/ruleset_binder.h"

namespace jasper::battle_edits::damage_traces
{

namespace
{

using battles::BattleInfo;
using battles::kNone8;

constexpr const char* kDamage = "damage";

void check(const BattleProject& project, const HitChoice& hit)
{
   level_rules::check(project, hit.attacker.level);
   level_rules::check(project, hit.defender.level, "defender level");

   for (const BattlerChoice* one : {&hit.attacker, &hit.defender})
   {
      record::check_stat_input(project, "gene", {one->gene});
      record::check_stat_input(project, "training", {one->training});
   }
}

Bounds range_of(const BattleInfo& battle, int stat)
{
   int stage = at(battle.stats, stat).stage;
   return stage == kNone8 ? Bounds() : at(battle.stages, stage).scale.range;
}

/// Gives a battler the stage of a stat.
/// @return the stage's number and its value, held to its range
std::pair<int, int64_t> staged(const BattleInfo& battle, BattlerView& battler, int stat, int64_t value)
{
   int stage = at(battle.stats, stat).stage;

   if (stage == kNone8)
   {
      return {stage, 0};
   }

   int64_t held = at(battle.stages, stage).scale.range.clamp(value);
   battler.stages[static_cast<size_t>(stage)] = held;
   return {stage, held};
}

/// Runs the damage pipeline and writes its steps down.
void run(DamageTrace& made, const BoundRuleset& rules, const PointRunner& points, int64_t roll,
         const std::vector<int64_t>& factors)
{
   std::deque<int64_t> given;
   Values inputs;

   for (const auto& [name, value] : made.inputs)
   {
      inputs[name] = value;
   }

   auto point = [&](const std::string& name, int64_t value)
   {
      given.push_back(value);
      return points.run(name, value);
   };
   PipelineRun result = ruleset_binder::run(
      rules, kDamage, inputs, {.point = point, .roll = ruleset_binder::fixed_roll(roll), .types = factors});
   const std::vector<PipelineStep>& steps = rules.pipelines.at(kDamage).steps;
   made.damage = result.outputs.at(kDamage);

   for (const TracedStep& one : result.trace)
   {
      std::optional<int64_t> before;

      if (one.kind == StepKind::Point)
      {
         before = given.front();
         given.pop_front();
      }

      made.steps.push_back({static_cast<int>(one.index), one.variable, before, one.value,
                            pipelines::text_of(steps.at(one.index))});
   }
}

} // namespace

DamageTrace of(const BattleProject& project, const HitChoice& hit)
{
   std::shared_ptr<const BattleInfo> compiled = project.compiled();
   const BattleInfo& battle = *compiled;
   check(project, hit);

   int move = *BattlerView::index_of(battle, "moves", hit.move, "move");
   int weather = BattlerView::index_of(battle, "weathers", hit.weather, "weather").value_or(kNone8);
   BattlerView user(battle, hit.attacker);
   BattlerView target(battle, hit.defender);
   const battles::MoveInfo& used = at(battle.moves, move);
   const battles::CategoryInfo& category = at(battle.categories, used.category);

   if (!category.is_damaging())
   {
      deny(hit.move, "'s category ", at(battle.names["categories"], used.category), " is not damaging");
   }

   auto [offense, offense_stage] = staged(battle, user, category.offense, hit.attacker.stage);
   auto [defense, defense_stage] = staged(battle, target, category.defense, hit.defender.stage);
   int type = PointRunner(battle, {.user = &user, .target = &target, .move = move, .weather = weather}).hit_type();
   battles::TypeEffect effect = battle.chart.effect(type, target.types);
   std::vector<std::string> types = battle.names["types"];
   DamageTrace made = {.damage = 0, .decisive = effect.decisive, .inputs = {}, .steps = {},
                       .hit_type = at(types, type), .own_type = at(types, used.type)};

   made.inputs.add("level", user.level);
   made.inputs.add("move_power", used.power);
   made.inputs.add("offense_raw", at(user.stats, category.offense));
   made.inputs.add("offense_stage", offense_stage);
   made.inputs.add("defense_raw", at(target.stats, category.defense));
   made.inputs.add("defense_stage", defense_stage);
   made.inputs.add("crit", hit.is_critical ? 1 : 0);
   made.inputs.add("spread", hit.is_spread ? 1 : 0);
   made.inputs.add("same_type", place_of_first(user.types, [&](int one) { return one == type; }) >= 0 ? 1 : 0);
   made.inputs.add("type_exp", effect.exp);
   made.inputs.add("offense_stage_id", offense);
   made.inputs.add("defense_stage_id", defense);

   if (effect.decisive)
   {
      made.damage = *effect.decisive == battles::chart_compiler::kZero ? 0 : target.hp;
      return made;
   }

   PointRunner points(battle, {.user = &user, .target = &target, .move = move, .weather = weather,
                               .is_critical = hit.is_critical, .type = type});
   run(made, battle.pipelines, points, hit.roll, effect.factors);
   return made;
}

std::vector<std::string> moves_of(const BattleInfo& battle)
{
   std::vector<std::string> names = battle.names["moves"];
   std::vector<std::string> found;

   for (size_t i = 0; i < battle.moves.size(); i++)
   {
      if (at(battle.categories, battle.moves[i].category).is_damaging())
      {
         found.push_back(names.at(i));
      }
   }

   return found;
}

std::pair<Bounds, Bounds> stages_of(const BattleInfo& battle, const std::string& move)
{
   int place = index_of(battle.names["moves"], move);

   if (place < 0 || !at(battle.categories, at(battle.moves, place).category).is_damaging())
   {
      return {};
   }

   const battles::CategoryInfo& category = at(battle.categories, at(battle.moves, place).category);
   return {range_of(battle, category.offense), range_of(battle, category.defense)};
}

} // namespace jasper::battle_edits::damage_traces
