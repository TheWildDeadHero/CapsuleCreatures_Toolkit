using Jade.Core.Compilers.Battles;

namespace Jade.Core.Battles.Structure;

/// <summary>How a field of a condition is edited.</summary>
internal enum ConditionField
{
   Switch,
   Byte,
   Layers,
   Share,
   Odds,
   Skip,
   Turns,
   Types,
   Type,
   MoveFlag,
   Tags,
   Escalating,
   Duration,
   Counts,
   Clears,
   Chain,
   Bound,
}

/// <summary>A kind of conditions: statuses, volatiles, weathers, side and field conditions.</summary>
/// <param name="name">What one is called.</param>
/// <param name="list">Its list in the structure.</param>
/// <param name="most">The most of them.</param>
/// <param name="fields">Their fields.</param>
/// <param name="slots">The texts every one of them has, or null when a record names its own.</param>
/// <param name="usual_slots">The texts such a record usually has.</param>
/// <param name="arguments">The placeholders of their texts.</param>
internal sealed record ConditionKind(string name, string list, int most,
                                     OrderedDictionary<string, ConditionField> fields, IReadOnlyList<string>? slots,
                                     IReadOnlyList<string> usual_slots, IReadOnlyList<string> arguments)
{
   public const string STATUS = "status";
   public const string VOLATILE = "volatile";
   public const string WEATHER = "weather";
   public const string SIDE = "side_condition";
   public const string FIELD = "field_condition";
   private const string TAGS = "tags";
   private const string IMMUNE = "immune_types";
   private const string TURNS = "turns";
   private const string RESIDUAL = "residual";

   /// <summary>The kinds.</summary>
   public static readonly IReadOnlyList<ConditionKind> ALL =
   [
      new(STATUS, "statuses", BattleCompiler.LIMITS["statuses"], new()
      {
         [RESIDUAL] = ConditionField.Share, ["escalating"] = ConditionField.Escalating,
         ["skip"] = ConditionField.Odds, ["cure"] = ConditionField.Odds, [TURNS] = ConditionField.Turns,
         [IMMUNE] = ConditionField.Types, ["thawed_by_move"] = ConditionField.MoveFlag,
         ["thawed_by_hit"] = ConditionField.Type, ["cured_on_switch"] = ConditionField.Switch,
         ["color"] = ConditionField.Byte, [TAGS] = ConditionField.Tags,
      }, ConditionCompiler.STATUS_TEXTS, [], [STATUS, "user"]),
      new(WEATHER, "weathers", BattleCompiler.LIMITS["weathers"], new()
      {
         [RESIDUAL] = ConditionField.Share, [IMMUNE] = ConditionField.Types, [TURNS] = ConditionField.Byte,
         [TAGS] = ConditionField.Tags,
      }, ConditionCompiler.WEATHER_TEXTS, [], ["user"]),
      new(VOLATILE, "volatiles", VolatileCompiler.MAX_VOLATILES, new()
      {
         ["duration"] = ConditionField.Duration, ["counts"] = ConditionField.Counts,
         ["counter"] = ConditionField.Switch, ["word"] = ConditionField.Switch,
         ["clears_on"] = ConditionField.Clears, ["passes"] = ConditionField.Switch, ["skip"] = ConditionField.Skip,
         ["chain"] = ConditionField.Chain, ["hud"] = ConditionField.Switch, [TAGS] = ConditionField.Tags,
         ["bound_to"] = ConditionField.Bound,
      }, null, ["start", "already", "end", "skip"], ["target", "user"]),
      new(SIDE, "side_conditions", VolatileCompiler.MAX_SIDE_CONDITIONS, new()
      {
         [TURNS] = ConditionField.Byte, ["layers"] = ConditionField.Layers, [TAGS] = ConditionField.Tags,
      }, null, ["start", "already", "end"], ["target", "user"]),
      new(FIELD, "field_conditions", VolatileCompiler.MAX_FIELD_CONDITIONS, new()
      {
         [TURNS] = ConditionField.Byte, [TAGS] = ConditionField.Tags,
      }, null, ["start", "already", "end"], ["target", "user"]),
   ];

   /// <summary>A kind by the name of one.</summary>
   public static ConditionKind of(string name) => ALL.First(one => one.name == name);
}
