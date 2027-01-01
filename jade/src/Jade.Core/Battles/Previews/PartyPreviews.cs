using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What the nursery takes, and who of a party can do what on the map.</summary>
internal static class PartyPreviews
{
   private const string FEE = "nursery_fee";
   private const string GAIN = "nursery_gain";

   /// <summary>The fee for taking a creature back.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="nursery">The nursery's name, or null for the first.</param>
   /// <param name="gained">The levels it gained.</param>
   /// <param name="level">Its level.</param>
   /// <param name="count">How many creatures stay there.</param>
   /// <param name="species">Its species, or null.</param>
   public static long fee_of(BattleInfo battle, string? nursery, long gained, long level, long count,
                             string? species = null)
   {
      return find(battle, nursery) is not NurseryInfo { charges: true } one ? 0
         : one.fee != Checks.NONE16
            ? own_value(battle, one.fee, [level, gained, count, 0], species, RulesetLimits.COMBINE_VALUE_MAX)
            : run(battle, FEE, new() { ["levels_gained"] = gained, ["level"] = level, ["count"] = count }, "fee");
   }

   /// <summary>The experience a creature gains at a step.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="nursery">The nursery's name, or null for the first.</param>
   /// <param name="level">The creature's level.</param>
   /// <param name="slot">Its place in the nursery.</param>
   /// <param name="count">How many creatures stay there.</param>
   /// <param name="species">Its species, or null.</param>
   public static long gain_of(BattleInfo battle, string? nursery, long level, long slot, long count = 1,
                              string? species = null)
   {
      return find(battle, nursery) is not NurseryInfo { gains: true } one ? 0
         : one.gain != Checks.NONE16
            ? own_value(battle, one.gain, [level, 0, count, slot], species, RulesetLimits.U16_MAX)
            : run(battle, GAIN, new() { ["level"] = level, ["slot"] = slot }, "gain");
   }

   /// <summary>The first member of a party that can use each field action, or null.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="party">The party's records.</param>
   /// <param name="game">The game's flags and variables ("flag.NAME", "var.NAME"), or null.</param>
   public static OrderedDictionary<string, int?> users_of_actions(BattleInfo battle, IReadOnlyList<JsonObject> party,
                                                                  IReadOnlyDictionary<string, long>? game = null)
   {
      OrderedDictionary<string, int?> found = [];

      foreach (FieldAction action in battle.field.actions)
      {
         GrowthRule rule = battle.growth_rules.rules[action.rule];
         int member = party.Index().Where(one => rule.holds(GrowthValues.of(
                         battle, rule.scope, one.Item, FieldCompiler.LEAD_TRIGGER, null, null, game)))
                           .Select(one => one.Index).FirstOrDefault(-1);
         found[action.name] = member < 0 ? null : member;
      }

      return found;
   }

   private static NurseryInfo? find(BattleInfo battle, string? name)
   {
      return battle.combine.nurseries.FirstOrDefault(one => name is null || one.name == name);
   }

   private static long run(BattleInfo battle, string pipeline, Dictionary<string, long> inputs, string output)
   {
      return RulesetBinder.run_pipeline(battle.pipelines, pipeline, inputs).outputs[output];
   }

   private static long own_value(BattleInfo battle, int expression, IReadOnlyList<long> stay, string? species, long top)
   {
      List<JsonObject> records = species is null ? []
         : [new JsonObject { ["species"] = species, ["level"] = stay[0] }];
      Dictionary<string, long> values = CombineValues.of_inputs(battle, [NurseryCompiler.STAY], [0], records);

      foreach ((string part, long value) in NurseryCompiler.STAY_PARTS.Zip(stay))
      {
         values[part] = value;
      }

      return Math.Clamp(CombineValues.value_of(battle, expression, values), 0, top);
   }
}
