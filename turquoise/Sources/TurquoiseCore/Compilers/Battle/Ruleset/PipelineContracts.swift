/// What the engine passes to a pipeline and stores of its results.
public struct PipelineContract
{
   /// The pipeline's name.
   public let name: String

   /// The inputs, in the engine's order.
   public let inputs: [String]

   /// The outputs with the range the engine stores each in; the first is the result.
   public let outputs: OrderedMap<String, ValueRange>

   /// Whether it runs outside battle and has no point steps.
   public let no_points: Bool

   /// The steps a ruleset without the pipeline gets, or nil when every ruleset needs it.
   public let default_steps: Json?

   init(_ name: String, _ inputs: [String], _ outputs: [(String, ValueRange)], no_points: Bool = false,
        default_steps: Json? = nil)
   {
      self.name = name
      self.inputs = inputs
      self.outputs = OrderedMap(outputs)
      self.no_points = no_points
      self.default_steps = default_steps
   }
}

extension RulesetLanguage
{
   private static let ODDS_RANGE = ValueRange(0, U16_MAX)
   private static let SCALE_ONE = 1 << Q8_SHIFT

   /// Outputs of a pipeline that draws: the result, its chance and what it is out of.
   private static func drawn(_ result: String) -> [(String, ValueRange)]
   {
      return [(result, BOOL_RANGE), ("chance", ODDS_RANGE), ("out_of", ODDS_RANGE)]
   }

   private static let SURE_ODDS = [("sure", BOOL_RANGE), ("chance", ValueRange(0, DRAW_SPAN)),
                                   ("out_of", ValueRange(1, DRAW_SPAN))]

   private static let HIT_INPUTS = ["level", "move_power", "offense_raw", "offense_stage", "defense_raw",
                                    "defense_stage"]
   private static let STAGE_IDS = ["offense_stage_id", "defense_stage_id"]
   private static let COMBINE_INPUTS = ["method", "count", "level_min", "level_max", "level_avg"]

   private static let PLAIN_ODDS: Json = [
      ["let": "chance", "expr": "effect_chance"],
      ["let": "out_of", "expr": "effect_out_of"],
      ["roll": "r", "span": "if(chance < out_of, out_of, 0)"],
      ["let": "hit", "expr": "chance >= out_of || r < chance"],
   ]

   /// The table's odds times the hooks' scale, keeping the scale's fraction while there is room for it.
   private static let PLAIN_ENCOUNTER_RATE: Json = [
      ["let": "sure", "expr": "0"],
      ["let": "chance", "expr": .string("if(rate_m <= \(SCALE_ONE), rate_n * rate_scale, " +
                                        "rate_n * rate_scale >> \(Q8_SHIFT))"), "range": [0, .int(DRAW_SPAN)]],
      ["let": "out_of", "expr": .string("if(rate_m <= \(SCALE_ONE), rate_m << \(Q8_SHIFT), rate_m)"),
       "range": [1, .int(DRAW_SPAN)]],
   ]

   /// Every pipeline the engine runs.
   nonisolated(unsafe) public static let PIPELINES: [PipelineContract] = [
      PipelineContract("damage", HIT_INPUTS + ["crit", "spread", "same_type", "type_exp"] + STAGE_IDS,
                       [("damage", ODDS_RANGE)]),
      PipelineContract("self_hit", HIT_INPUTS + STAGE_IDS, [("damage", ODDS_RANGE)]),
      PipelineContract("speed", ["speed_raw", "speed_stage", "speed_stage_id"], [("speed", ValueRange(1, U16_MAX))]),
      PipelineContract("accuracy", ["move_accuracy", "accuracy_stage", "evasion_stage"], drawn("hit")),
      PipelineContract("crit", ["crit_stage", "move_crit_stage"], drawn("crit")),
      PipelineContract("effect_odds", ["effect_chance", "effect_out_of", "user_stat", "target_stat", "user_level",
                                       "target_level"], drawn("hit"), default_steps: PLAIN_ODDS),
      PipelineContract("ai_score", ["so_far", "damage", "ko", "damaging", "move_accuracy", "move_statuses", "user_hp",
                                    "user_max_hp", "target_hp", "target_max_hp", "turn"], [("score", INT16_RANGE)],
                       default_steps: [["let": "score", "expr": "0"]]),
      PipelineContract("recruit_odds", ["target_hp", "target_max_hp", "recruit_rate", "bonus", "status_bonus",
                                        "target_level", "user_level", "turn", "rate_bonus"], SURE_ODDS,
                       default_steps: [["let": "sure", "expr": "0"], ["let": "chance", "expr": "0"],
                                       ["let": "out_of", "expr": "1"]]),
      PipelineContract("encounter_rate", ["rate_n", "rate_m", "rate_scale", "lead_level", "method"], SURE_ODDS,
                       no_points: true, default_steps: PLAIN_ENCOUNTER_RATE),
      PipelineContract("encounter_level", ["min_level", "max_level", "lead_level", "level_bias", "method"],
                       [("level", ValueRange(0, BYTE_MAX))], no_points: true,
                       default_steps: [["roll": "r", "span": "max_level - min_level + 1"],
                                       ["let": "level", "expr": "min_level + r"]]),
      PipelineContract("combine_odds", COMBINE_INPUTS + ["same_species", "value"], [("odds", ODDS_RANGE)],
                       no_points: true,
                       default_steps: [["let": "odds", "expr": .string("min(value, \(U16_MAX))")]]),
      PipelineContract("combine_fee", COMBINE_INPUTS + ["result_level", "value"],
                       [("fee", ValueRange(0, COMBINE_VALUE_MAX))], no_points: true,
                       default_steps: [["let": "fee", "expr": "value"]]),
      PipelineContract("nursery_gain", ["level", "slot"], [("gain", ODDS_RANGE)], no_points: true,
                       default_steps: [["let": "gain", "expr": "1"]]),
      PipelineContract("nursery_fee", ["levels_gained", "level", "count"],
                       [("fee", ValueRange(0, COMBINE_VALUE_MAX))], no_points: true,
                       default_steps: [["let": "fee", "expr": "0"]]),
   ]

   /// The contract of a pipeline, or nil for an unknown name.
   public static func contract(_ name: String) -> PipelineContract? { PIPELINES.first { $0.name == name } }

   /// Pipelines a ruleset may leave out.
   public static var OPTIONAL_PIPELINES: [String] { PIPELINES.filter { $0.default_steps != nil }.map(\.name) }
}
