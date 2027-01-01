using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Binds a ruleset's pipelines to the numbers of a battle.</summary>
internal static class PipelineBinder
{
   private static readonly Bounds zero = new(0, 0);
   private static readonly Bounds one = new(1, 1);

   /// <summary>Binds the pipelines of a finished battle.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="fewest_records">The fewest creatures a combination takes.</param>
   public static BoundRuleset bind(BattleInfo battle, int fewest_records)
   {
      Ruleset ruleset = battle.ruleset;
      string where = battle.ruleset_name;
      BoundRuleset bound = RulesetBinder.bind(ruleset, numbers_of(battle, fewest_records), where);
      Bounds speed = bound.pipelines["speed"].ranges["speed"];

      foreach (string key in new[] { "speed", "foe_speed" })
      {
         bool known = ruleset.inputs.TryGetValue(key, out Bounds have);

         if (!known || !have.holds(speed))
         {
            throw new ManifestError($"{where}: input {quote(key)} must cover {speed} (the speed pipeline's output, " +
                                    $"which escape_odds is given){(known ? $"; it declares {have}" : "")}");
         }
      }

      return bound;
   }

   private static PipelineBattle numbers_of(BattleInfo battle, int fewest_records)
   {
      int crit = StatCompiler.stage_of_kind(battle.stages, "crit");
      static int? index(int stage) => stage == NONE8 ? null : stage;
      return new PipelineBattle
      {
         stat_cap = battle.rules.stat_cap, level_max = battle.rules.level_max,
         stages = battle.stages.Select(stage => stage.scale).ToList(),
         stat_stage = index(StatCompiler.shared_stat_stage(battle.stages)),
         accuracy_stage = index(StatCompiler.stage_of_kind(battle.stages, "accuracy")),
         evasion_stage = index(StatCompiler.stage_of_kind(battle.stages, "evasion")),
         crit_stage = crit != NONE8 && battle.stages[crit].scale.odds is not null ? crit : null,
         chart = battle.chart.scale, inputs = inputs_of(battle, fewest_records),
      };
   }

   private static Dictionary<string, IReadOnlyDictionary<string, Bounds>> inputs_of(BattleInfo battle,
                                                                                    int fewest_records)
   {
      IReadOnlyList<StatInfo> stats = battle.stats;
      List<MoveInfo> formula_moves = battle.moves.Where(move => move.formula).ToList();
      List<CategoryInfo> damaging = battle.categories.Where(category => category.is_damaging).ToList();
      CategoryInfo self_hit = battle.categories[battle.rules.self_hit_category];
      int order = stats.Index().First(stat => stat.Item.order).Index;
      Bounds odds = stats.FirstOrDefault(stat => stat.odds)?.bounds ?? zero;
      Bounds counts = new(fewest_records, RulesetLimits.MAX_COMBINE_COUNT);
      return new Dictionary<string, IReadOnlyDictionary<string, Bounds>>
      {
         ["damage"] = damage(stats, damaging, around(formula_moves.Select(move => (long)move.power), one)),
         ["self_hit"] = damage(stats, [self_hit], around([battle.rules.self_hit_power], one)),
         ["speed"] = new Dictionary<string, Bounds>
         {
            ["speed_raw"] = stats[order].bounds!.Value, ["speed_stage_id"] = stage_ids(stats, [order]),
         },
         ["accuracy"] = new Dictionary<string, Bounds>
         {
            ["move_accuracy"] = around(battle.moves.Where(move => move.accuracy != 0).Select(move =>
                                                                                             (long)move.accuracy),
                                       one),
         },
         ["crit"] = new Dictionary<string, Bounds>
         {
            ["move_crit_stage"] = around(formula_moves.Select(move => (long)move.crit_stage), zero),
         },
         ["effect_odds"] = new Dictionary<string, Bounds> { ["user_stat"] = odds, ["target_stat"] = odds },
         ["recruit_odds"] = new Dictionary<string, Bounds>
         {
            ["recruit_rate"] = battle.recruit?.rate_range ?? zero,
               ["status_bonus"] = battle.recruit?.bonus_range ?? zero,
         },
         ["combine_odds"] = new Dictionary<string, Bounds> { ["count"] = counts },
         ["combine_fee"] = new Dictionary<string, Bounds> { ["count"] = counts },
      };
   }

   private static Dictionary<string, Bounds> damage(IReadOnlyList<StatInfo> stats, List<CategoryInfo> categories,
                                                    Bounds power)
   {
      List<int> offenses = categories.Select(category => category.offense).ToList();
      List<int> defenses = categories.Select(category => category.defense).ToList();
      return new Dictionary<string, Bounds>
      {
         ["move_power"] = power, ["offense_raw"] = around(stats, offenses), ["defense_raw"] = around(stats, defenses),
         ["offense_stage_id"] = stage_ids(stats, offenses), ["defense_stage_id"] = stage_ids(stats, defenses),
      };
   }

   private static Bounds around(IReadOnlyList<StatInfo> stats, List<int> which)
   {
      return around(which.SelectMany(i => new[] { stats[i].bounds!.Value.low, stats[i].bounds!.Value.high }), one);
   }

   private static Bounds around(IEnumerable<long> values, Bounds missing)
   {
      List<long> all = values.ToList();
      return all.Count > 0 ? Bounds.around(all) : missing;
   }

   private static Bounds stage_ids(IReadOnlyList<StatInfo> stats, List<int> which)
   {
      return around(which.Select(i => (long)stats[i].stage), new Bounds(NONE8, NONE8));
   }
}
