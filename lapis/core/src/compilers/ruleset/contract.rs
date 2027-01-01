//! What the engine asks of a ruleset: its formula slots, its pipelines with their inputs and outputs, the helpers
//! pipelines call, and the limits.

use super::Range;

/// The ruleset schema.
pub const SCHEMA: &str = "capsule.ruleset/2";

/// Formula slots the engine calls, with their input names in call order (capsule/battle/ruleset.h declares the same
/// functions).
pub const FORMULA_SLOTS: [(&str, &[&str]); 3] = [
   (
      "exp_gain",
      &[
         "yield",
         "level",
         "victor_level",
         "participants",
         "foe_rank",
         "outsider",
      ],
   ),
   ("reward", &["reward_base", "level"]),
   ("escape_odds", &["speed", "foe_speed", "attempts"]),
];

/// Formula slots that are gone, with what replaced them (refused with this migration message).
pub const RETIRED_SLOTS: [(&str, &str); 1] = [(
   "pp_max",
   "the pp_max slot is gone: a move resource's \"max\" names a formula of (base, raises); declare it as a named formula, e.g. \"pp_max\": {\"args\": [\"pp_base\", \"pp_ups\"], \"expr\": ..., \"range\": ...} (tools/battle_resources.py migrates a battle)",
)];

/// Inputs of every stat formula, in call order (rules::stat passes the stat index first).
pub const STAT_INPUTS: [&str; 6] = ["base", "gene", "training", "awaken", "level", "trait_pct"];

/// Inputs a growth-rate expression may use (tables built at compile time).
pub const GROWTH_INPUTS: [&str; 1] = ["n"];

/// Int32 bounds every intermediate must stay inside.
pub const INT32: (i64, i64) = (-2_147_483_648, 0x7fffffff);

/// Largest shift amount of << and >> (int32: a shift by 32 or more, or by a negative amount, is undefined in C++).
pub const SHIFT_MAX: i64 = 31;

/// The bit operators: bitwise and, or, exclusive or (unary ~ is the tree's "inv" node).
pub const BIT_OPERATORS: [&str; 3] = ["&", "|", "^"];

/// The shift operators.
pub const SHIFT_OPERATORS: [&str; 2] = ["<<", ">>"];

/// Functions and their argument counts.
pub const FUNCTIONS: [(&str, usize); 7] = [
   ("min", 2),
   ("max", 2),
   ("clamp", 3),
   ("abs", 1),
   ("isqrt", 1),
   ("isqrt_ceil", 1),
   ("if", 3),
];

/// Pipeline helpers and their argument counts (capsule/battle/pipeline.h, capsule/battle/ruleset.h).
pub const HELPERS: [(&str, usize); 8] = [
   ("staged", 2),
   ("accuracy_staged", 2),
   ("stage_scale", 3),
   ("crit_chance", 1),
   ("crit_out_of", 1),
   ("mulq8", 2),
   ("pow2", 2),
   ("type_scale", 1),
];

/// Constants the battle rules give pipelines (and the battle values bind takes them from).
pub const BATTLE_CONSTANTS: [(&str, &str); 2] = [("STAT_CAP", "stat_cap"), ("LEVEL_MAX", "level_max")];

/// First level a growth table computes (index 0 is unused; level 1 starts with no EXP).
pub const FIRST_GROWN_LEVEL: i64 = 2;

/// A stage's range lies within \[-STAGE_LIMIT, STAGE_LIMIT\] (battle::kStageLimit).
pub const STAGE_LIMIT: i64 = 15;

/// "No stage" (battle::kNone8): a stage id input of a stat without a stage.
pub const NO_STAGE: i64 = 0xff;

/// Types per battler (kMaxTypesPer).
pub const MAX_TYPES_PER: i64 = 3;

/// Q8 factor of x1 (a type chart tier, the neutral factor).
pub const Q8_ONE: i64 = 256;

/// Combine modes of the type chart's scaling tiers (battle::Combine order).
pub const COMBINE_MODES: [&str; 3] = ["exponent", "multiply", "sequential"];

/// Inputs a run_pipeline caller may leave out, with the value the engine passes for "none".
pub const INPUT_DEFAULTS: [(&str, i64); 4] = [
   ("offense_stage_id", 0xff),
   ("defense_stage_id", 0xff),
   ("speed_stage_id", 0xff),
   ("rate_bonus", 0),
];

/// Pow2: most doublings.
pub const POW2_MAX_UP: i64 = 8;

/// Pow2: most halvings.
pub const POW2_MAX_DOWN: i64 = 16;

/// Bits a Q8 factor is scaled by (mulq8).
pub const Q8_SHIFT: i64 = 8;

/// Highest 16-bit value (point handlers see the value clamped to \[0, U16_MAX\]; stats, odds).
pub const U16_MAX: i64 = 0xffff;

/// Values a roll may span (rng::below scales a 16-bit draw to any span up to 65536; a recruit check's odds are n in
/// 65536).
pub const DRAW_SPAN: i64 = 65_536;

/// Range of a 0/1 value.
pub const BOOL_RANGE: (i64, i64) = (0, 1);

/// Range of a 16-bit signed value (an AI score the ai_score pipeline sees and adds).
pub const INT16_RANGE: (i64, i64) = (-32_768, 0x7fff);

/// Highest percent (a move's accuracy).
pub const PERCENT_MAX: i64 = 100;

/// Highest byte.
pub const BYTE_MAX: i64 = 0xff;

/// Range a point handler sees its value in.
pub const POINT_VALUE_RANGE: (i64, i64) = (0, 0xffff);

/// Most points (battle::kMaxPoints).
pub const MAX_POINTS: usize = 16;

/// Most sources of one point (kMaxPointSources).
pub const MAX_POINT_SOURCES: usize = 8;

/// Point sources in battle::PointSource order (the move's own handlers, each side condition on a battler's side and
/// each volatile it has).
pub const POINT_SOURCES: [&str; 12] = [
   "user.passive",
   "user.item",
   "user.status",
   "target.passive",
   "target.item",
   "target.status",
   "weather",
   "move",
   "user.side",
   "target.side",
   "user.volatile",
   "target.volatile",
];

/// Sources a point may name without a battler (they mean the holder's).
pub const HOLDER_SOURCES: [&str; 5] = ["passive", "item", "status", "side", "volatile"];

/// The point the engine runs on a move's type before the chart and same-type checks of its hits
/// (battle::Rules::move_type_point): a ruleset that declares a point of this name lets handlers change a move's
/// type (a value that names no type keeps the move's own).
pub const MOVE_TYPE_POINT: &str = "move_type";

/// Point holders (self is the user: pipelines of one battler).
pub const HOLDERS: [&str; 3] = ["user", "target", "self"];

/// The combination pipelines' value input (the method's expression, clamped into it by the engine) and the highest
/// fee.
pub const COMBINE_VALUE_MAX: i64 = 0xffffff;

/// The most combination methods (combine::kMaxMethods; the pipelines' method input).
pub const MAX_COMBINE_METHODS: i64 = 16;

/// The most records one combination takes on any platform (build_settings max_combine_inputs).
pub const MAX_COMBINE_COUNT: i64 = 8;

/// The fewest records one combination takes.
pub const PAIR_COUNT: i64 = 2;

/// The most nursery slots on any platform (build_settings max_nursery_slots; combine::kMaxNurserySlots).
pub const MAX_NURSERY_SLOTS: i64 = 8;

/// The encounter_rate pipeline's rate_scale input: Q8 (256 = x1) up to this (x16; the engine clamps the hooks'
/// product to it, so rate_n * rate_scale stays inside 32 bits).
pub const MAX_RATE_SCALE: i64 = 4096;

/// Highest encounter method index (encounter::kMaxMethods - 1).
pub const MAX_ENCOUNTER_METHOD: i64 = 15;

/// Highest stat of the neutral battle (stats are stored in 16 bits).
pub const NEUTRAL_STAT_CAP: i64 = 0xffff;

/// Highest level of the neutral battle (levels are stored in 8 bits).
pub const NEUTRAL_LEVEL_MAX: i64 = 0xff;

/// A pipeline the engine runs.
pub struct PipelineContract {
   /// Its name.
   pub name: &'static str,
   /// Its inputs, in the order the engine lists them.
   pub inputs: &'static [&'static str],
   /// Its outputs, with the range the engine stores each in.
   pub outputs: &'static [(&'static str, Range)],
   /// Whether it is pure arithmetic, run out of battle: point steps are refused.
   pub no_points: bool,
}

/// The pipelines the engine runs.
pub const PIPELINES: [PipelineContract; 14] = [
   PipelineContract {
      name: "damage",
      inputs: &[
         "level",
         "move_power",
         "offense_raw",
         "offense_stage",
         "defense_raw",
         "defense_stage",
         "crit",
         "spread",
         "same_type",
         "type_exp",
         "offense_stage_id",
         "defense_stage_id",
      ],
      outputs: &[("damage", (0, 65535))],
      no_points: false,
   },
   PipelineContract {
      name: "self_hit",
      inputs: &[
         "level",
         "move_power",
         "offense_raw",
         "offense_stage",
         "defense_raw",
         "defense_stage",
         "offense_stage_id",
         "defense_stage_id",
      ],
      outputs: &[("damage", (0, 65535))],
      no_points: false,
   },
   PipelineContract {
      name: "speed",
      inputs: &["speed_raw", "speed_stage", "speed_stage_id"],
      outputs: &[("speed", (1, 65535))],
      no_points: false,
   },
   PipelineContract {
      name: "accuracy",
      inputs: &["move_accuracy", "accuracy_stage", "evasion_stage"],
      outputs: &[("hit", (0, 1)), ("chance", (0, 65535)), ("out_of", (0, 65535))],
      no_points: false,
   },
   PipelineContract {
      name: "crit",
      inputs: &["crit_stage", "move_crit_stage"],
      outputs: &[("crit", (0, 1)), ("chance", (0, 65535)), ("out_of", (0, 65535))],
      no_points: false,
   },
   PipelineContract {
      name: "effect_odds",
      inputs: &[
         "effect_chance",
         "effect_out_of",
         "user_stat",
         "target_stat",
         "user_level",
         "target_level",
      ],
      outputs: &[("hit", (0, 1)), ("chance", (0, 65535)), ("out_of", (0, 65535))],
      no_points: false,
   },
   PipelineContract {
      name: "ai_score",
      inputs: &[
         "so_far",
         "damage",
         "ko",
         "damaging",
         "move_accuracy",
         "move_statuses",
         "user_hp",
         "user_max_hp",
         "target_hp",
         "target_max_hp",
         "turn",
      ],
      outputs: &[("score", (-32768, 32767))],
      no_points: false,
   },
   PipelineContract {
      name: "recruit_odds",
      inputs: &[
         "target_hp",
         "target_max_hp",
         "recruit_rate",
         "bonus",
         "status_bonus",
         "target_level",
         "user_level",
         "turn",
         "rate_bonus",
      ],
      outputs: &[("sure", (0, 1)), ("chance", (0, 65536)), ("out_of", (1, 65536))],
      no_points: false,
   },
   PipelineContract {
      name: "encounter_rate",
      inputs: &["rate_n", "rate_m", "rate_scale", "lead_level", "method"],
      outputs: &[("sure", (0, 1)), ("chance", (0, 65536)), ("out_of", (1, 65536))],
      no_points: true,
   },
   PipelineContract {
      name: "encounter_level",
      inputs: &["min_level", "max_level", "lead_level", "level_bias", "method"],
      outputs: &[("level", (0, 255))],
      no_points: true,
   },
   PipelineContract {
      name: "combine_odds",
      inputs: &[
         "method",
         "count",
         "level_min",
         "level_max",
         "level_avg",
         "same_species",
         "value",
      ],
      outputs: &[("odds", (0, 65535))],
      no_points: true,
   },
   PipelineContract {
      name: "combine_fee",
      inputs: &[
         "method",
         "count",
         "level_min",
         "level_max",
         "level_avg",
         "result_level",
         "value",
      ],
      outputs: &[("fee", (0, 16777215))],
      no_points: true,
   },
   PipelineContract {
      name: "nursery_gain",
      inputs: &["level", "slot"],
      outputs: &[("gain", (0, 65535))],
      no_points: true,
   },
   PipelineContract {
      name: "nursery_fee",
      inputs: &["levels_gained", "level", "count"],
      outputs: &[("fee", (0, 16777215))],
      no_points: true,
   },
];

/// A step of a pipeline a ruleset leaves out: the key, the name it sets, its expression and, for some, its range.
pub type DefaultStep = (&'static str, &'static str, &'static str, Option<Range>);

/// Pipelines a ruleset may leave out, with the steps the engine then runs.
pub const OPTIONAL_PIPELINES: [(&str, &[DefaultStep]); 9] = [
   (
      "effect_odds",
      &[
         ("let", "chance", "effect_chance", None),
         ("let", "out_of", "effect_out_of", None),
         ("roll", "r", "if(chance < out_of, out_of, 0)", None),
         ("let", "hit", "chance >= out_of || r < chance", None),
      ],
   ),
   ("ai_score", &[("let", "score", "0", None)]),
   (
      "recruit_odds",
      &[
         ("let", "sure", "0", None),
         ("let", "chance", "0", None),
         ("let", "out_of", "1", None),
      ],
   ),
   (
      "encounter_rate",
      &[
         ("let", "sure", "0", None),
         (
            "let",
            "chance",
            "if(rate_m <= 256, rate_n * rate_scale, rate_n * rate_scale >> 8)",
            Some((0, 65536)),
         ),
         (
            "let",
            "out_of",
            "if(rate_m <= 256, rate_m << 8, rate_m)",
            Some((1, 65536)),
         ),
      ],
   ),
   (
      "encounter_level",
      &[
         ("roll", "r", "max_level - min_level + 1", None),
         ("let", "level", "min_level + r", None),
      ],
   ),
   ("combine_odds", &[("let", "odds", "min(value, 65535)", None)]),
   ("combine_fee", &[("let", "fee", "value", None)]),
   ("nursery_gain", &[("let", "gain", "1", None)]),
   ("nursery_fee", &[("let", "fee", "0", None)]),
];

/// Whether a formula is one the engine calls itself.
pub fn is_slot(name: &str) -> bool {
   FORMULA_SLOTS.iter().any(|(slot, _)| *slot == name)
}

/// Whether pipelines have a helper of this name.
pub fn is_helper(name: &str) -> bool {
   HELPERS.iter().any(|(helper, _)| *helper == name)
}

/// Whether the language has a function of this name.
pub fn is_function(name: &str) -> bool {
   FUNCTIONS.iter().any(|(function, _)| *function == name)
}

/// The contract of a pipeline.
pub fn pipeline(name: &str) -> Option<&'static PipelineContract> {
   PIPELINES.iter().find(|contract| contract.name == name)
}
