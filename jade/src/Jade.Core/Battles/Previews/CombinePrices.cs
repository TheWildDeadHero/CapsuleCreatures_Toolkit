using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;

namespace Jade.Core.Battles.Previews;

/// <summary>The levels, fees and odds of a combination method.</summary>
/// <param name="given">The inputs.</param>
/// <param name="index">The method's number.</param>
internal sealed class CombinePrices(CombineInputs given, int index)
{
   private const int NO_EXPRESSION = Checks.NONE16;
   private const string LEVEL_MIN = "level_min";
   private const string LEVEL_MAX = "level_max";
   private const string LEVEL_AVERAGE = "level_avg";
   private const string SAME = "same_species";
   private const string RESULT_LEVEL = ValueScope.RESULT + ".level";

   private readonly BattleInfo battle = given.battle;
   private readonly CombineMethod method = given.method;

   /// <summary>The method's odds.</summary>
   public long odds()
   {
      return method.odds == NO_EXPRESSION ? 1
         : run("combine_odds", bounded(CombineValues.value_of(battle, method.odds, given.values)), "odds", 1);
   }

   /// <summary>The level a result gets.</summary>
   /// <param name="species">The result, or null while it is not known.</param>
   public long level_of(int? species)
   {
      long level = CombineValues.value_of(battle, method.level, CombineValues.with(
         given.values, CombineValues.of_species(battle, species, ValueScope.RESULT)));
      return Math.Clamp(level, 1, battle.rules.level_max);
   }

   /// <summary>The level and the fee of what a rule gives; a drawn result has the highest fee.</summary>
   public (long level, long fee) of(RuleResult result)
   {
      int? known = result.kind == ResultKind.Drawn ? null : result.value;
      long level = level_of(known);
      return (level, method.fee == NO_EXPRESSION ? 0
                 : known is int species ? fee_of(species, level)
                 : result.pool.Select(one => fee_of(one, level_of(one))).DefaultIfEmpty(0).Max());
   }

   /// <summary>The weight of a result.</summary>
   public long weight_of(CombineRule rule, RuleResult result, long level)
   {
      if (rule.weight == NO_EXPRESSION)
      {
         return 1;
      }

      bool is_drawn = result.kind == ResultKind.Drawn;
      Dictionary<string, long> values = CombineValues.with(
         given.values, CombineValues.of_species(battle, is_drawn ? null : result.value, ValueScope.RESULT));
      values[RESULT_LEVEL] = is_drawn ? 0 : level;
      return Math.Clamp(CombineValues.value_of(battle, rule.weight, values), 0, Checks.NONE16);
   }

   private static long bounded(long value) => Math.Clamp(value, 0, RulesetLimits.COMBINE_VALUE_MAX);

   private long fee_of(int species, long level)
   {
      Dictionary<string, long> values = CombineValues.with(
         given.values, CombineValues.of_species(battle, species, ValueScope.RESULT));
      values[RESULT_LEVEL] = level;
      return run("combine_fee", bounded(CombineValues.value_of(battle, method.fee, values)), "fee", level);
   }

   private long run(string pipeline, long value, string output, long level)
   {
      Dictionary<string, long> values = given.values;
      Dictionary<string, long> inputs = new()
      {
         ["method"] = index, ["count"] = Math.Max(1, values[CombineValues.COUNT]),
         [LEVEL_MIN] = Math.Max(1, values[LEVEL_MIN]), [LEVEL_MAX] = Math.Max(1, values[LEVEL_MAX]),
         [LEVEL_AVERAGE] = Math.Max(1, values[LEVEL_AVERAGE]), [SAME] = values[SAME], ["result_level"] = level,
         ["value"] = value,
      };
      return RulesetBinder.run_pipeline(battle.pipelines, pipeline, inputs).outputs[output];
   }
}
