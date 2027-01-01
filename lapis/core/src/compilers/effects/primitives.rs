//! The statements that act on a battle, their arguments and what they cost, and the functions of expressions.

use super::references::U8_MAX;
use crate::compilers::ruleset::Range;

/// Operand stack slots per run (kEffectStack).
pub const EFFECT_STACK: i64 = 16;

/// Locals per run (kEffectLocals).
pub const EFFECT_LOCALS: i64 = 8;

/// Nested sub calls (kEffectCallDepth).
pub const EFFECT_CALL_DEPTH: i64 = 4;

/// Nested runs (kMaxEffectDepth).
pub const MAX_EFFECT_DEPTH: i64 = 4;

/// Worst-case events of a hook program (kHookEventBudget).
pub const HOOK_EVENT_BUDGET: i64 = 32;

/// Events of one battle step (kEventsPerStep): a top-level segment's budget.
pub const EVENTS_PER_STEP: i64 = 128;

/// Highest repeat bound (kMaxRepeat).
pub const MAX_REPEAT: i64 = 16;

/// Operands a primitive pops at most (kMaxActionArgs; set_types takes this many types).
pub const MAX_ACTION_ARGS: i64 = 3;

/// Values of one pick table.
pub const MAX_PICK: i64 = 8;

/// Volatile counters per battler.
pub const MAX_COUNTERS: i64 = 8;

/// Volatile words per battler.
pub const MAX_WORDS: i64 = 4;

/// Owner tags (bits of Owner::tags).
pub const MAX_TAGS: i64 = 16;

/// No text (kNoText).
pub const NO_TEXT: i64 = 0xffff;

/// Largest id of an 8-bit immediate.
pub const MAX_ID8: i64 = 0xff;

/// Largest 16-bit id (kNoText excluded).
pub const MAX_ID16: i64 = 65_534;

/// Battler sets (BattlerSet order).
pub const BATTLER_SETS: [&str; 5] = ["foes", "adjacent_foes", "allies", "others", "all"];

/// Modify modes (ModifyMode order).
pub const MODIFY_MODES: [&str; 3] = ["by", "add", "set"];

/// Switch modes (SwitchMode order).
pub const SWITCH_MODES: [&str; 3] = ["pass", "ask", "random"];

/// Request kinds (AskKind order).
pub const ASK_KINDS: [&str; 3] = ["switch_target", "learn_move", "choice"];

/// The inheritance primitives in combine::InheritOp order (the Inherit op's mode).
pub const INHERIT_KINDS: [&str; 4] = ["inherit", "inherit_pick", "inherit_odds", "inherit_add"];

/// The most elements inherit_pick takes (a per-stat role's elements: battle::kMaxStats).
pub const MAX_INHERIT_PICK: i64 = 32;

/// Encounter primitives in battle::EncounterOp order (the Encounter op's mode).
pub const ENCOUNTER_KINDS: [&str; 7] = [
   "encounter_rate",
   "encounter_levels",
   "encounter_level_bias",
   "encounter_skip_below",
   "encounter_type",
   "encounter_field",
   "encounter_reroll",
];

/// The range of `recruit WHO BONUS rate N`'s rate (recruit_odds' rate_bonus input; the engine clamps it too).
pub const RECRUIT_RATE_RANGE: (i64, i64) = (-255, 0xff);

/// Highest amount `field_effect start NAME N` takes (battlec/field.py MAX_AMOUNT: the effect's u16 variable).
pub const FIELD_EFFECT_MAX_AMOUNT: i64 = 0xffff;

/// Largest odds operand (battle::effect_odds_of clamps n and m to 1..this, kMaxU16): an operand whose analysed
/// range passes it is refused; one whose range is unknown is clamped at run time.
pub const ODDS_OPERAND_MAX: i64 = 0xffff;

/// Functions that draw.
pub const RNG_FUNCTIONS: [&str; 4] = ["between", "chance", "odds", "rand"];

/// Statement words (never local names).
pub const STATEMENT_WORDS: [&str; 23] = [
   "and", "ask", "call", "chance", "else", "fail", "for", "if", "in", "into", "let", "max", "not", "on",
   "or", "point", "repeat", "return", "stop", "sub", "tags", "when", "yield",
];

/// Words that end a block's flow.
pub const TERMINAL_STATEMENTS: [&str; 5] = ["block", "fail", "immune", "return", "stop"];

/// Functions of expressions, with the fewest and most arguments each takes.
pub const FUNCTIONS: [(&str, (usize, usize)); 12] = [
   ("min", (2, 2)),
   ("max", (2, 2)),
   ("clamp", (3, 3)),
   ("abs", (1, 1)),
   ("pick", (2, 9)),
   ("scale", (2, 2)),
   ("chance", (2, 2)),
   ("between", (2, 2)),
   ("rand", (1, 1)),
   ("is_foe", (2, 2)),
   ("is_ally", (2, 2)),
   ("odds", (2, 4)),
];

/// How a statement's argument is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Argument {
   /// A battler.
   Subject,
   /// `side(battler)`.
   Side,
   /// A name of a list.
   Id(&'static str),
   /// A name of a list, or nothing.
   OptionalId(&'static str),
   /// An expression.
   Expression,
   /// An expression, or nothing.
   OptionalExpression,
   /// Expressions with commas between them.
   Expressions,
   /// Any of these words; each is a key of the statement.
   Flags(&'static [&'static str]),
   /// One of these words; nothing written means the first of the pair, when it has one.
   Mode(Option<&'static str>, &'static [&'static str]),
   /// A word and an expression, or nothing.
   Keyword(&'static str),
   /// A word and a battler, or nothing.
   KeywordSubject(&'static str),
   /// A word and a name of a list, or nothing.
   KeywordId(&'static str, &'static str),
}

/// A statement that acts on the battle: its name, and its arguments by their keys.
pub type Primitive = (&'static str, &'static [(&'static str, Argument)]);

/// Every such statement.
pub const PRIMITIVES: [Primitive; 57] = [
   ("damage", &[]),
   (
      "damage_hp",
      &[
         ("who", Argument::Subject),
         ("amount", Argument::Expression),
         ("", Argument::Flags(&["typed", "quiet", "no_faint_check"])),
      ],
   ),
   ("self_hit", &[("power", Argument::Expression)]),
   (
      "heal",
      &[("who", Argument::Subject), ("amount", Argument::Expression)],
   ),
   (
      "inflict",
      &[
         ("who", Argument::Subject),
         ("status", Argument::Id("statuses")),
         ("", Argument::Flags(&["quiet"])),
      ],
   ),
   (
      "cure",
      &[("who", Argument::Subject), ("", Argument::Flags(&["quiet"]))],
   ),
   (
      "stage",
      &[
         ("who", Argument::Subject),
         ("stage", Argument::Id("stages")),
         ("delta", Argument::Expression),
         ("", Argument::Flags(&["quiet", "silent"])),
      ],
   ),
   (
      "vol_on",
      &[
         ("who", Argument::Subject),
         ("volatile", Argument::Id("volatiles")),
         ("turns", Argument::OptionalExpression),
      ],
   ),
   (
      "vol_off",
      &[
         ("who", Argument::Subject),
         ("volatile", Argument::Id("volatiles")),
      ],
   ),
   (
      "side_on",
      &[
         ("side", Argument::Side),
         ("condition", Argument::Id("side_conditions")),
         ("turns", Argument::OptionalExpression),
         ("", Argument::Flags(&["add_layer"])),
      ],
   ),
   (
      "side_off",
      &[
         ("side", Argument::Side),
         ("condition", Argument::Id("side_conditions")),
      ],
   ),
   (
      "field_on",
      &[
         ("condition", Argument::Id("field_conditions")),
         ("turns", Argument::OptionalExpression),
      ],
   ),
   ("field_off", &[("condition", Argument::Id("field_conditions"))]),
   (
      "weather",
      &[
         ("weather", Argument::Id("weathers")),
         ("turns", Argument::OptionalExpression),
      ],
   ),
   (
      "switch",
      &[
         ("who", Argument::Subject),
         ("mode", Argument::Mode(Some("ask"), &["pass", "ask", "random"])),
      ],
   ),
   (
      "lock",
      &[("who", Argument::Subject), ("", Argument::Flags(&["free"]))],
   ),
   ("unlock", &[("who", Argument::Subject)]),
   (
      "use_move",
      &[
         ("who", Argument::Subject),
         ("move", Argument::Expression),
         ("unless", Argument::KeywordId("unless", "move_flags")),
      ],
   ),
   ("set_target", &[("who", Argument::Expression)]),
   ("credit", &[("amount", Argument::Expression)]),
   ("consume_item", &[("who", Argument::Subject)]),
   (
      "set_item",
      &[("who", Argument::Subject), ("item", Argument::Expression)],
   ),
   (
      "set_passive",
      &[("who", Argument::Subject), ("passive", Argument::Expression)],
   ),
   (
      "set_types",
      &[("who", Argument::Subject), ("types", Argument::Expressions)],
   ),
   (
      "modify",
      &[
         ("mode", Argument::Mode(None, &["by", "add", "set"])),
         ("value", Argument::Expression),
      ],
   ),
   ("immune", &[("heal", Argument::Keyword("heal"))]),
   ("block", &[("text", Argument::OptionalId("texts"))]),
   ("text", &[("text", Argument::Id("texts"))]),
   (
      "say",
      &[
         ("msg", Argument::Id("messages")),
         ("at", Argument::KeywordSubject("at")),
         ("about", Argument::KeywordSubject("about")),
         ("value", Argument::Keyword("value")),
      ],
   ),
   ("announce", &[]),
   ("cue", &[("cue", Argument::Id("cues"))]),
   (
      "restore",
      &[
         ("who", Argument::Subject),
         ("resource", Argument::Id("resources")),
         ("amount", Argument::OptionalExpression),
         ("", Argument::Flags(&["every_slot"])),
      ],
   ),
   (
      "raise",
      &[
         ("who", Argument::Subject),
         ("resource", Argument::Id("resources")),
         ("amount", Argument::Expression),
         ("", Argument::Flags(&["every_slot"])),
      ],
   ),
   ("reset_stages", &[("who", Argument::Subject)]),
   (
      "delay",
      &[
         ("who", Argument::Subject),
         ("amount", Argument::Expression),
         ("turns", Argument::Expression),
      ],
   ),
   (
      "delay_hit",
      &[
         ("who", Argument::Subject),
         ("turns", Argument::Expression),
         ("hit", Argument::Id("delayed_hits")),
      ],
   ),
   ("absorb", &[]),
   ("reward", &[("amount", Argument::Expression)]),
   ("end_battle", &[]),
   (
      "teach",
      &[("who", Argument::Subject), ("move", Argument::Expression)],
   ),
   (
      "recruit",
      &[
         ("who", Argument::Subject),
         ("bonus", Argument::Expression),
         ("rate", Argument::Keyword("rate")),
      ],
   ),
   ("keep_item", &[]),
   (
      "form",
      &[("who", Argument::Subject), ("form", Argument::Id("forms"))],
   ),
   ("transform", &[("who", Argument::Subject)]),
   (
      "train",
      &[
         ("who", Argument::Subject),
         ("stat", Argument::Id("stats")),
         ("amount", Argument::Expression),
      ],
   ),
   (
      "encounter_rate",
      &[("n", Argument::Expression), ("d", Argument::Expression)],
   ),
   (
      "encounter_levels",
      &[("lo", Argument::Expression), ("hi", Argument::Expression)],
   ),
   ("encounter_level_bias", &[("amount", Argument::Expression)]),
   ("encounter_skip_below", &[("level", Argument::Expression)]),
   (
      "encounter_type",
      &[
         ("type", Argument::Id("types")),
         ("n", Argument::Expression),
         ("d", Argument::Expression),
      ],
   ),
   (
      "encounter_field",
      &[
         ("field", Argument::Id("species_fields")),
         ("value", Argument::Expression),
         ("n", Argument::Expression),
         ("d", Argument::Expression),
      ],
   ),
   ("encounter_reroll", &[]),
   (
      "field_effect",
      &[
         ("mode", Argument::Mode(None, &["start"])),
         ("effect", Argument::Id("field_effects")),
         ("amount", Argument::Expression),
      ],
   ),
   (
      "inherit",
      &[
         ("role", Argument::Id("roles")),
         ("from", Argument::KeywordSubject("from")),
      ],
   ),
   (
      "inherit_pick",
      &[("role", Argument::Id("roles")), ("count", Argument::Expression)],
   ),
   (
      "inherit_odds",
      &[
         ("role", Argument::Id("roles")),
         ("from", Argument::KeywordSubject("from")),
         ("n", Argument::Expression),
         ("d", Argument::Expression),
      ],
   ),
   (
      "inherit_add",
      &[("role", Argument::Id("roles")), ("amount", Argument::Expression)],
   ),
];

/// Operands of the statements that change an encounter roll, with their ranges.
pub const ENCOUNTER_ARGUMENTS: [(&str, &[(&str, Range)]); 7] = [
   ("encounter_rate", &[("n", (0, U8_MAX)), ("d", (1, U8_MAX))]),
   (
      "encounter_levels",
      &[("lo", (-255, U8_MAX)), ("hi", (-255, U8_MAX))],
   ),
   ("encounter_level_bias", &[("amount", (0, U8_MAX))]),
   ("encounter_skip_below", &[("level", (0, U8_MAX))]),
   ("encounter_type", &[("n", (0, U8_MAX)), ("d", (1, U8_MAX))]),
   (
      "encounter_field",
      &[("value", (0, 65535)), ("n", (0, U8_MAX)), ("d", (1, U8_MAX))],
   ),
   ("encounter_reroll", &[]),
];

/// The most events a statement emits itself, and the hooks it runs. `own:LIST:HOOK` is the hook of the condition
/// it names.
pub const STATEMENT_EVENTS: [(&str, i64, &[&str]); 58] = [
   (
      "damage",
      4,
      &["before_damage", "damaging_hit", "after_hit", "update", "faint"],
   ),
   ("damage_hp", 2, &["before_damage", "update", "faint"]),
   ("self_hit", 3, &["update", "faint"]),
   ("heal", 1, &["update"]),
   (
      "inflict",
      2,
      &["own:statuses:try_start", "set_status", "own:statuses:start"],
   ),
   ("cure", 1, &["own:statuses:end"]),
   ("stage", 1, &["stage_change"]),
   ("vol_on", 1, &["own:volatiles:try_start", "own:volatiles:start"]),
   ("vol_off", 1, &["own:volatiles:end"]),
   (
      "side_on",
      1,
      &["own:side_conditions:try_start", "own:side_conditions:start"],
   ),
   ("side_off", 1, &["own:side_conditions:end"]),
   (
      "field_on",
      1,
      &["own:field_conditions:try_start", "own:field_conditions:start"],
   ),
   ("field_off", 1, &["own:field_conditions:end"]),
   (
      "weather",
      2,
      &["own:weathers:try_start", "own:weathers:end", "own:weathers:start"],
   ),
   ("switch", 4, &["switch_out", "switch_in"]),
   ("lock", 0, &[]),
   ("unlock", 0, &[]),
   ("use_move", 0, &[]),
   ("set_target", 0, &[]),
   ("credit", 0, &[]),
   ("consume_item", 1, &[]),
   ("set_item", 1, &[]),
   ("set_passive", 1, &[]),
   ("set_types", 1, &[]),
   ("modify", 0, &[]),
   ("immune", 1, &["update"]),
   ("block", 1, &[]),
   ("text", 1, &[]),
   ("say", 1, &[]),
   ("announce", 1, &[]),
   ("cue", 1, &[]),
   ("ask", 1, &[]),
   ("restore", 1, &["update"]),
   ("raise", 1, &[]),
   ("reset_stages", 0, &[]),
   ("delay", 0, &[]),
   ("reward", 0, &[]),
   ("end_battle", 1, &[]),
   ("teach", 1, &[]),
   ("delay_hit", 0, &[]),
   ("absorb", 0, &[]),
   ("recruit", 20, &["recruited"]),
   ("keep_item", 0, &[]),
   ("form", 2, &[]),
   ("transform", 6, &[]),
   ("train", 1, &[]),
   ("encounter_rate", 0, &[]),
   ("encounter_levels", 0, &[]),
   ("encounter_level_bias", 0, &[]),
   ("encounter_skip_below", 0, &[]),
   ("encounter_type", 0, &[]),
   ("encounter_field", 0, &[]),
   ("encounter_reroll", 0, &[]),
   ("field_effect", 0, &[]),
   ("inherit", 0, &[]),
   ("inherit_pick", 0, &[]),
   ("inherit_odds", 0, &[]),
   ("inherit_add", 0, &[]),
];

/// The arguments of a statement that acts on the battle.
pub fn primitive(word: &str) -> Option<&'static [(&'static str, Argument)]> {
   PRIMITIVES
      .iter()
      .find(|(name, _)| *name == word)
      .map(|(_, arguments)| *arguments)
}

/// The fewest and most arguments of a function.
pub fn function(name: &str) -> Option<(usize, usize)> {
   FUNCTIONS
      .iter()
      .find(|(own, _)| *own == name)
      .map(|(_, counts)| *counts)
}

/// What a statement can cost: its own events and the hooks it runs.
pub(super) fn statement_events(word: &str) -> Option<(i64, &'static [&'static str])> {
   STATEMENT_EVENTS
      .iter()
      .find(|(name, ..)| *name == word)
      .map(|(_, events, hooks)| (*events, *hooks))
}
