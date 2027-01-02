/// What a battle gives its ruleset's pipelines: caps, stages and the type chart.
public struct BattleValues
{
   /// One stage a battle raises and lowers.
   public struct Stage: Equatable
   {
      /// What it scales: stat, accuracy, evasion or crit.
      public var kind: String

      /// Its lowest and highest value.
      public var range: ValueRange

      /// A multiplier per value, or nil.
      public var table: [Ratio]?

      /// The odds per value of the crit stage, or nil.
      public var odds: [Ratio]?

      /// The named formula that scales, or nil.
      public var formula: String?

      public init(kind: String, range: ValueRange, table: [Ratio]? = nil, odds: [Ratio]? = nil, formula: String? = nil)
      {
         self.kind = kind
         self.range = range
         self.table = table
         self.odds = odds
         self.formula = formula
      }
   }

   /// A multiplier or odds, not reduced.
   public struct Ratio: Equatable
   {
      public let n: Int
      public let d: Int

      public init(_ n: Int, _ d: Int)
      {
         self.n = n
         self.d = d
      }

      /// The pair as a manifest writes it.
      public var json: Json { [.int(n), .int(d)] }
   }

   /// The tiers of the type chart that scale damage.
   public struct Chart: Equatable
   {
      /// How the tiers of several types combine.
      public var combine: String

      /// The tiers' factors in 8-bit fixed point.
      public var factors: [Int]

      /// The factors' exponents of two.
      public var exponents: [Int]

      /// Most types per battler.
      public var types: Int

      public init(combine: String, factors: [Int], exponents: [Int], types: Int)
      {
         self.combine = combine
         self.factors = factors
         self.exponents = exponents
         self.types = types
      }
   }

   public var stat_cap: Int
   public var level_max: Int
   public var stages: [Stage]

   /// Which stage each helper reads, or nil when the battle has none.
   public var stat_stage: Int?
   public var accuracy_stage: Int?
   public var evasion_stage: Int?
   public var crit_stage: Int?

   public var chart: Chart

   /// Narrower ranges of pipeline inputs, by pipeline and input.
   public var inputs: [String: [String: ValueRange]] = [:]

   public init(stat_cap: Int, level_max: Int, stages: [Stage], stat_stage: Int?, accuracy_stage: Int?,
               evasion_stage: Int?, crit_stage: Int?, chart: Chart)
   {
      self.stat_cap = stat_cap
      self.level_max = level_max
      self.stages = stages
      self.stat_stage = stat_stage
      self.accuracy_stage = accuracy_stage
      self.evasion_stage = evasion_stage
      self.crit_stage = crit_stage
      self.chart = chart
   }

   private static let ANY_STAGE = ValueRange(-RulesetLanguage.STAGE_LIMIT, RulesetLanguage.STAGE_LIMIT)
   private static let CRIT_STAGE = ValueRange(0, RulesetLanguage.STAGE_LIMIT)

   /// A battle with the engine's own limits and x1 everywhere, for checking a ruleset without a game.
   public static let NEUTRAL = BattleValues(
      stat_cap: RulesetLanguage.U16_MAX, level_max: RulesetLanguage.BYTE_MAX,
      stages: [Stage(kind: "stat", range: ANY_STAGE), Stage(kind: "accuracy", range: ANY_STAGE),
               Stage(kind: "evasion", range: ANY_STAGE),
               Stage(kind: "crit", range: CRIT_STAGE,
                     odds: Array(repeating: Ratio(0, 1), count: RulesetLanguage.STAGE_LIMIT + 1))],
      stat_stage: 0, accuracy_stage: 1, evasion_stage: 2, crit_stage: 3,
      chart: Chart(combine: "exponent", factors: [RulesetLanguage.Q8_ONE], exponents: [0],
                   types: RulesetLanguage.MAX_TYPES_PER))

   // -- stages -------------------------------------------------------------------------------------------------------

   /// The stage a helper reads.
   func stage(for helper: String) throws -> Int
   {
      let (index, why): (Int?, String)

      switch helper
      {
         case "staged":
            (index, why) = (stat_stage, "the table every stat stage shares, but the stat stages' tables differ or " +
                                        "there are none (stage_scale(offense_stage_id, v, stage) names the stat's " +
                                        "own stage)")

         case "accuracy_staged":
            (index, why) = (accuracy_stage, "the accuracy stage, but the battle has none (a stage of kind accuracy)")

         default:
            (index, why) = (crit_stage, "the crit stage's odds, but the battle has no crit stage with an odds table")
      }

      guard let index else
      {
         throw RulesetError("\(helper)() scales by \(why)")
      }

      return index
   }

   /// The crit stage's odds at a value, moved into its range.
   func crit_odds(_ value: Int, _ helper: String) throws -> Ratio
   {
      let stage = stages[try stage(for: helper)]
      return stage.odds?[stage.range.clamp(value) - stage.range.lo] ?? Ratio(0, 1)
   }

   /// The values the stages of a kind can take; 0 alone when there are none.
   func stage_range(_ kind: String) -> ValueRange
   {
      let found = stages.filter { $0.kind == kind }.map(\.range)
      return found.dropFirst().reduce(found.first ?? ValueRange(0, 0)) { $0.joined($1) }
   }

   // -- pipeline inputs ----------------------------------------------------------------------------------------------

   /// The range of every pipeline input the engine passes.
   func pipeline_inputs() -> [String: [String: ValueRange]]
   {
      typealias L = RulesetLanguage
      let stage = stage_range("stat")
      let stats = ValueRange(1, stat_cap)
      let points = ValueRange(0, stat_cap)
      let level = ValueRange(1, level_max)
      let lead = ValueRange(0, level_max)
      let power = ValueRange(1, L.U16_MAX >> L.Q8_SHIFT)
      let ids = ValueRange(0, L.NO_STAGE)
      let word = ValueRange(0, L.U16_MAX)
      let odds = ValueRange(1, L.U16_MAX)
      let byte = ValueRange(0, L.BYTE_MAX)
      let steps = chart.combine == "exponent" ? chart.exponents + [0] : [0]
      let exponent = ValueRange(chart.types * steps.min()!, chart.types * steps.max()!)
      let crit = stage_range("crit")
      let method = ValueRange(0, L.MAX_ENCOUNTER_METHOD)
      let hit = ["level": level, "move_power": power, "offense_raw": stats, "offense_stage": stage,
                 "defense_raw": stats, "defense_stage": stage, "offense_stage_id": ids, "defense_stage_id": ids]
      let combine = ["method": ValueRange(0, L.MAX_COMBINE_METHODS - 1),
                     "count": ValueRange(L.PAIR_COUNT, L.MAX_COMBINE_COUNT), "level_min": level, "level_max": level,
                     "level_avg": level, "value": ValueRange(0, L.COMBINE_VALUE_MAX)]

      var found = [
         "damage": hit.merging(["crit": L.BOOL_RANGE, "spread": L.BOOL_RANGE, "same_type": L.BOOL_RANGE,
                                "type_exp": exponent]) { $1 },
         "self_hit": hit,
         "speed": ["speed_raw": stats, "speed_stage": stage, "speed_stage_id": ids],
         "accuracy": ["move_accuracy": power, "accuracy_stage": stage_range("accuracy"),
                      "evasion_stage": stage_range("evasion")],
         "crit": ["crit_stage": crit, "move_crit_stage": ValueRange(0, crit.hi)],
         "effect_odds": ["effect_chance": odds, "effect_out_of": odds, "user_stat": points, "target_stat": points,
                         "user_level": level, "target_level": level],
         "ai_score": ["so_far": L.INT16_RANGE, "damage": word, "ko": L.BOOL_RANGE, "damaging": L.BOOL_RANGE,
                      "move_accuracy": ValueRange(0, L.PERCENT_MAX), "move_statuses": byte, "user_hp": points,
                      "user_max_hp": stats, "target_hp": points, "target_max_hp": stats, "turn": word],
         "recruit_odds": ["target_hp": points, "target_max_hp": stats, "recruit_rate": byte, "bonus": byte,
                          "status_bonus": byte, "target_level": level, "user_level": level, "turn": word,
                          "rate_bonus": ValueRange(-L.BYTE_MAX, L.BYTE_MAX)],
         "encounter_rate": ["rate_n": word, "rate_m": odds, "rate_scale": ValueRange(0, L.MAX_RATE_SCALE),
                            "lead_level": lead, "method": method],
         "encounter_level": ["min_level": level, "max_level": level, "lead_level": lead, "level_bias": byte,
                             "method": method],
         "combine_odds": combine.merging(["same_species": L.BOOL_RANGE]) { $1 },
         "combine_fee": combine.merging(["result_level": level]) { $1 },
         "nursery_gain": ["level": level, "slot": ValueRange(0, L.MAX_NURSERY_SLOTS - 1)],
         "nursery_fee": ["levels_gained": lead, "level": level, "count": ValueRange(0, L.MAX_NURSERY_SLOTS)],
      ]

      for (pipeline, narrower) in inputs
      {
         found[pipeline]?.merge(narrower) { $1 }
      }

      return found
   }
}
