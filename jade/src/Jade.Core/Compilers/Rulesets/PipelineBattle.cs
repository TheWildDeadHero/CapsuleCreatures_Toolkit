namespace Jade.Core.Compilers.Rulesets;

/// <summary>How a stage changes a value.</summary>
internal sealed class StageScale
{
   /// <summary>"stat", "accuracy", "evasion" or "crit".</summary>
   public required string kind { get; init; }

   /// <summary>Its lowest and highest stage.</summary>
   public required Bounds range { get; init; }

   /// <summary>The factor of each stage, or null.</summary>
   public IReadOnlyList<(long number, long of)>? table { get; init; }

   /// <summary>The odds of each critical hit stage, or null.</summary>
   public IReadOnlyList<(long number, long of)>? odds { get; init; }

   /// <summary>The named formula that scales a value, or null.</summary>
   public string? formula { get; init; }
}

/// <summary>What the pipelines know of the type chart.</summary>
/// <param name="combine">How the tiers of several types join.</param>
/// <param name="factors">The tiers' multipliers, 256 for x1.</param>
/// <param name="exps">The tiers' powers of two.</param>
/// <param name="types">Most types a creature has.</param>
internal sealed record ChartScale(string combine, IReadOnlyList<long> factors, IReadOnlyList<long> exps, long types);

/// <summary>The battle's numbers the pipelines are checked against and run with.</summary>
internal sealed record PipelineBattle
{
   private const int STAT_STAGE = 0;
   private const int ACCURACY_STAGE = 1;
   private const int EVASION_STAGE = 2;
   private const int CRIT_STAGE = 3;

   /// <summary>Largest value of a stat.</summary>
   public long stat_cap { get; init; } = RulesetLimits.U16_MAX;

   /// <summary>Highest level.</summary>
   public long level_max { get; init; } = RulesetLimits.BYTE_MAX;

   /// <summary>The stages.</summary>
   public IReadOnlyList<StageScale> stages { get; init; } = neutral_stages();

   /// <summary>The stage whose table every stat stage shares, or null.</summary>
   public int? stat_stage { get; init; } = STAT_STAGE;

   /// <summary>The accuracy stage, or null.</summary>
   public int? accuracy_stage { get; init; } = ACCURACY_STAGE;

   /// <summary>The evasion stage, or null.</summary>
   public int? evasion_stage { get; init; } = EVASION_STAGE;

   /// <summary>The critical hit stage, or null.</summary>
   public int? crit_stage { get; init; } = CRIT_STAGE;

   /// <summary>The type chart.</summary>
   public ChartScale chart { get; init; } = new("exponent", [RulesetLimits.Q8_ONE], [0], RulesetLimits.MAX_TYPES_PER);

   /// <summary>Tighter ranges of some pipelines' inputs.</summary>
   public IReadOnlyDictionary<string, IReadOnlyDictionary<string, Bounds>> inputs { get; init; } =
      new Dictionary<string, IReadOnlyDictionary<string, Bounds>>();

   private static List<StageScale> neutral_stages()
   {
      Bounds around_zero = new(-RulesetLimits.STAGE_LIMIT, RulesetLimits.STAGE_LIMIT);
      return
      [
         new StageScale { kind = "stat", range = around_zero },
         new StageScale { kind = "accuracy", range = around_zero },
         new StageScale { kind = "evasion", range = around_zero },
         new StageScale
         {
            kind = "crit", range = new Bounds(0, RulesetLimits.STAGE_LIMIT),
            odds = Enumerable.Repeat((0L, 1L), RulesetLimits.STAGE_LIMIT + 1).ToList(),
         },
      ];
   }
}

/// <summary>What the helper functions of a pipeline read beside their arguments.</summary>
/// <param name="formulas">The named formulas.</param>
/// <param name="battle">The battle's numbers.</param>
/// <param name="types">The multipliers of the target's types, or null for their joined power of two.</param>
internal sealed record PipelineScope(IReadOnlyDictionary<string, Formula> formulas, PipelineBattle battle,
                                     IReadOnlyList<long>? types = null);
