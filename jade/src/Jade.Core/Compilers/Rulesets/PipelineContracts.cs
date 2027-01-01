using Jade.Core.Json;
using static Jade.Core.Compilers.Rulesets.RulesetLimits;

namespace Jade.Core.Compilers.Rulesets;

/// <summary>What the engine passes to a pipeline and reads from it.</summary>
/// <param name="struct_name">The engine's structure with the inputs.</param>
/// <param name="inputs">The inputs, in order.</param>
/// <param name="outputs">The outputs with the ranges the engine takes.</param>
/// <param name="has_points">Whether the pipeline may have points (one outside battle can't).</param>
internal sealed record PipelineContract(string struct_name, IReadOnlyList<string> inputs,
                                        OrderedDictionary<string, Bounds> outputs, bool has_points = true);

/// <summary>The engine's formulas and pipelines.</summary>
internal static class PipelineContracts
{
   /// <summary>Handlers of these sources belong to a point's holder.</summary>
   public static readonly IReadOnlyList<string> HOLDER_SOURCES = ["passive", "item", "status", "side", "volatile"];

   /// <summary>Whose handlers a point can run.</summary>
   public static readonly IReadOnlyList<string> HOLDERS = ["user", "target", "self"];

   /// <summary>The point that may change a move's type.</summary>
   public const string MOVE_TYPE_POINT = "move_type";

   /// <summary>Every source of handlers, in the engine's order.</summary>
   public static readonly IReadOnlyList<string> POINT_SOURCES =
   [
      "user.passive", "user.item", "user.status", "target.passive", "target.item", "target.status", "weather", "move",
      "user.side", "target.side", "user.volatile", "target.volatile",
   ];

   /// <summary>The range of a point's value where nothing else is said.</summary>
   public static readonly Bounds POINT_VALUE_RANGE = new(0, U16_MAX);

   /// <summary>The formulas the engine calls, with their inputs.</summary>
   public static readonly OrderedDictionary<string, IReadOnlyList<string>> FORMULA_SLOTS = new()
   {
      ["exp_gain"] = ["yield", "level", "victor_level", "participants", "foe_rank", "outsider"],
      ["reward"] = ["reward_base", "level"],
      ["escape_odds"] = ["speed", "foe_speed", "attempts"],
   };

   /// <summary>The inputs of every stat formula.</summary>
   public static readonly IReadOnlyList<string> STAT_INPUTS = ["base", "gene", "training", "awaken", "level",
                                                               "trait_pct"];

   /// <summary>Inputs a caller may leave out, with the value they have then.</summary>
   public static readonly IReadOnlyDictionary<string, long> INPUT_DEFAULTS = new Dictionary<string, long>
   {
      ["offense_stage_id"] = NO_STAGE, ["defense_stage_id"] = NO_STAGE, ["speed_stage_id"] = NO_STAGE,
      ["rate_bonus"] = 0,
   };

   private static readonly Bounds u16 = new(0, U16_MAX);
   private static readonly Bounds int16 = new(short.MinValue, short.MaxValue);
   private static readonly Bounds u8 = new(0, BYTE_MAX);
   private static readonly Bounds span = new(1, DRAW_SPAN);
   private static readonly Bounds value = new(0, COMBINE_VALUE_MAX);

   /// <summary>The pipelines.</summary>
   public static readonly OrderedDictionary<string, PipelineContract> PIPELINES = new()
   {
      ["damage"] = new("DamageInputs",
                       ["level", "move_power", "offense_raw", "offense_stage", "defense_raw", "defense_stage", "crit",
                        "spread", "same_type", "type_exp", "offense_stage_id", "defense_stage_id"],
                       new() { ["damage"] = u16 }),
      ["self_hit"] = new("SelfHitInputs",
                         ["level", "move_power", "offense_raw", "offense_stage", "defense_raw", "defense_stage",
                          "offense_stage_id", "defense_stage_id"], new() { ["damage"] = u16 }),
      ["speed"] = new("SpeedInputs", ["speed_raw", "speed_stage", "speed_stage_id"],
                      new() { ["speed"] = new(1, U16_MAX) }),
      ["accuracy"] = new("AccuracyInputs", ["move_accuracy", "accuracy_stage", "evasion_stage"],
                         new() { ["hit"] = Bounds.BOOL, ["chance"] = u16, ["out_of"] = u16 }),
      ["crit"] = new("CritInputs", ["crit_stage", "move_crit_stage"],
                     new() { ["crit"] = Bounds.BOOL, ["chance"] = u16, ["out_of"] = u16 }),
      ["effect_odds"] = new("EffectOddsInputs",
                            ["effect_chance", "effect_out_of", "user_stat", "target_stat", "user_level",
                             "target_level"],
                            new() { ["hit"] = Bounds.BOOL, ["chance"] = u16, ["out_of"] = u16 }),
      ["ai_score"] = new("AiScoreInputs",
                         ["so_far", "damage", "ko", "damaging", "move_accuracy", "move_statuses", "user_hp",
                          "user_max_hp", "target_hp", "target_max_hp", "turn"], new() { ["score"] = int16 }),
      ["recruit_odds"] = new("RecruitOddsInputs",
                             ["target_hp", "target_max_hp", "recruit_rate", "bonus", "status_bonus", "target_level",
                              "user_level", "turn", "rate_bonus"], odds_outputs()),
      ["encounter_rate"] = new("EncounterRateInputs", ["rate_n", "rate_m", "rate_scale", "lead_level", "method"],
                               odds_outputs(), false),
      ["encounter_level"] = new("EncounterLevelInputs",
                                ["min_level", "max_level", "lead_level", "level_bias", "method"],
                                new() { ["level"] = u8 }, false),
      ["combine_odds"] = new("CombineOddsInputs",
                             ["method", "count", "level_min", "level_max", "level_avg", "same_species", "value"],
                             new() { ["odds"] = u16 }, false),
      ["combine_fee"] = new("CombineFeeInputs",
                            ["method", "count", "level_min", "level_max", "level_avg", "result_level", "value"],
                            new() { ["fee"] = value }, false),
      ["nursery_gain"] = new("NurseryGainInputs", ["level", "slot"], new() { ["gain"] = u16 }, false),
      ["nursery_fee"] = new("NurseryFeeInputs", ["levels_gained", "level", "count"], new() { ["fee"] = value },
                            false),
   };

   private const string OPTIONAL_STEPS = """
      {
         "effect_odds": [
            {"let": "chance", "expr": "effect_chance"},
            {"let": "out_of", "expr": "effect_out_of"},
            {"roll": "r", "span": "if(chance < out_of, out_of, 0)"},
            {"let": "hit", "expr": "chance >= out_of || r < chance"}
         ],
         "ai_score": [{"let": "score", "expr": "0"}],
         "recruit_odds": [{"let": "sure", "expr": "0"}, {"let": "chance", "expr": "0"},
                          {"let": "out_of", "expr": "1"}],
         "encounter_rate": [{"let": "sure", "expr": "0"},
                            {"let": "chance",
                             "expr": "if(rate_m <= 256, rate_n * rate_scale, rate_n * rate_scale >> 8)",
                             "range": [0, 65536]},
                            {"let": "out_of", "expr": "if(rate_m <= 256, rate_m << 8, rate_m)", "range": [1, 65536]}],
         "encounter_level": [{"roll": "r", "span": "max_level - min_level + 1"},
                             {"let": "level", "expr": "min_level + r"}],
         "combine_odds": [{"let": "odds", "expr": "min(value, 65535)"}],
         "combine_fee": [{"let": "fee", "expr": "value"}],
         "nursery_gain": [{"let": "gain", "expr": "1"}],
         "nursery_fee": [{"let": "fee", "expr": "0"}]
      }
      """;

   /// <summary>The steps a pipeline has when the ruleset leaves it out.</summary>
   public static readonly JsonObject OPTIONAL_PIPELINES = (JsonObject)JsonText.parse(OPTIONAL_STEPS)!;

   /// <summary>The ranges of every pipeline's inputs in a battle.</summary>
   public static Dictionary<string, Dictionary<string, Bounds>> input_ranges(PipelineBattle battle)
   {
      Bounds stage = stage_range(battle, "stat");
      Bounds stat = new(1, battle.stat_cap);
      Bounds spent_stat = new(0, battle.stat_cap);
      Bounds level = new(1, battle.level_max);
      Bounds lead_level = new(0, battle.level_max);
      Bounds power = new(1, U16_MAX >> Q8_SHIFT);
      Bounds id = new(0, NO_STAGE);
      ChartScale chart = battle.chart;
      Bounds exponents = Bounds.around(chart.combine == "exponent" ? chart.exps.Append(0) : [0]);
      Bounds crit = stage_range(battle, "crit");
      Bounds combination = new(0, MAX_COMBINE_METHODS - 1);
      Bounds count = new(PAIR_COUNT, MAX_COMBINE_COUNT);
      Bounds method = new(0, MAX_ENCOUNTER_METHOD);

      Dictionary<string, Dictionary<string, Bounds>> found = new()
      {
         ["damage"] = new()
         {
            ["level"] = level, ["move_power"] = power, ["offense_raw"] = stat, ["offense_stage"] = stage,
            ["defense_raw"] = stat, ["defense_stage"] = stage, ["crit"] = Bounds.BOOL, ["spread"] = Bounds.BOOL,
            ["same_type"] = Bounds.BOOL,
            ["type_exp"] = new(chart.types * exponents.low, chart.types * exponents.high),
            ["offense_stage_id"] = id, ["defense_stage_id"] = id,
         },
         ["self_hit"] = new()
         {
            ["level"] = level, ["move_power"] = power, ["offense_raw"] = stat, ["offense_stage"] = stage,
            ["defense_raw"] = stat, ["defense_stage"] = stage, ["offense_stage_id"] = id, ["defense_stage_id"] = id,
         },
         ["speed"] = new() { ["speed_raw"] = stat, ["speed_stage"] = stage, ["speed_stage_id"] = id },
         ["accuracy"] = new()
         {
            ["move_accuracy"] = power, ["accuracy_stage"] = stage_range(battle, "accuracy"),
            ["evasion_stage"] = stage_range(battle, "evasion"),
         },
         ["crit"] = new() { ["crit_stage"] = crit, ["move_crit_stage"] = new(0, crit.high) },
         ["effect_odds"] = new()
         {
            ["effect_chance"] = new(1, U16_MAX), ["effect_out_of"] = new(1, U16_MAX), ["user_stat"] = spent_stat,
            ["target_stat"] = spent_stat, ["user_level"] = level, ["target_level"] = level,
         },
         ["ai_score"] = new()
         {
            ["so_far"] = int16, ["damage"] = u16, ["ko"] = Bounds.BOOL, ["damaging"] = Bounds.BOOL,
            ["move_accuracy"] = new(0, PERCENT_MAX), ["move_statuses"] = u8, ["user_hp"] = spent_stat,
            ["user_max_hp"] = stat, ["target_hp"] = spent_stat, ["target_max_hp"] = stat, ["turn"] = u16,
         },
         ["recruit_odds"] = new()
         {
            ["target_hp"] = spent_stat, ["target_max_hp"] = stat, ["recruit_rate"] = u8, ["bonus"] = u8,
            ["status_bonus"] = u8, ["target_level"] = level, ["user_level"] = level, ["turn"] = u16,
            ["rate_bonus"] = new(-BYTE_MAX, BYTE_MAX),
         },
         ["encounter_rate"] = new()
         {
            ["rate_n"] = u16, ["rate_m"] = new(1, U16_MAX), ["rate_scale"] = new(0, MAX_RATE_SCALE),
            ["lead_level"] = lead_level, ["method"] = method,
         },
         ["encounter_level"] = new()
         {
            ["min_level"] = level, ["max_level"] = level, ["lead_level"] = lead_level, ["level_bias"] = u8,
            ["method"] = method,
         },
         ["combine_odds"] = new()
         {
            ["method"] = combination, ["count"] = count, ["level_min"] = level, ["level_max"] = level,
            ["level_avg"] = level, ["same_species"] = Bounds.BOOL, ["value"] = value,
         },
         ["combine_fee"] = new()
         {
            ["method"] = combination, ["count"] = count, ["level_min"] = level, ["level_max"] = level,
            ["level_avg"] = level, ["result_level"] = level, ["value"] = value,
         },
         ["nursery_gain"] = new() { ["level"] = level, ["slot"] = new(0, MAX_NURSERY_SLOTS - 1) },
         ["nursery_fee"] = new()
         {
            ["levels_gained"] = lead_level, ["level"] = level, ["count"] = new(0, MAX_NURSERY_SLOTS),
         },
      };

      foreach ((string name, IReadOnlyDictionary<string, Bounds> given) in battle.inputs)
      {
         foreach ((string input, Bounds range) in given)
         {
            found[name][input] = range;
         }
      }

      return found;
   }

   private static OrderedDictionary<string, Bounds> odds_outputs()
   {
      return new() { ["sure"] = Bounds.BOOL, ["chance"] = new(0, DRAW_SPAN), ["out_of"] = span };
   }

   private static Bounds stage_range(PipelineBattle battle, string kind)
   {
      List<Bounds> found = battle.stages.Where(stage => stage.kind == kind).Select(stage => stage.range).ToList();
      return found.Count == 0 ? new Bounds(0, 0) : new Bounds(found.Min(b => b.low), found.Max(b => b.high));
   }
}
