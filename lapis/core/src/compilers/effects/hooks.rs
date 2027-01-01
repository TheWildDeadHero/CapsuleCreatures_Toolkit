//! The moments effect logic can handle: hooks, move phases and modifier points.

use crate::compilers::ruleset::Range;

/// Highest encounter method index (encounter::kMaxMethods - 1): the encounter hook's value.
pub const MAX_ENCOUNTER_METHOD: i64 = 15;

/// Highest step effect index (script::kMaxStepEffects - 1): the steps hook's value.
pub const MAX_STEP_EFFECT: i64 = 15;

/// The steps hook: `field.step_effect` reads its value.
pub const STEPS_HOOK: &str = "steps";

/// The combine hook (a combination's result record built from its inputs).
pub const COMBINE_HOOK: &str = "combine";

/// Highest combination method index (combine::kMaxMethods - 1): the combine hook's value.
pub const MAX_COMBINE_METHOD: i64 = 15;

/// Most inputs of a combination on any platform (combine::kMaxInputs).
pub const MAX_COMBINE_INPUTS: i64 = 8;

/// The hook a recruit device's after-catch effects run in (src/battle/recruit.cpp).
pub const RECRUITED_HOOK: &str = "recruited";

/// Condition owner kinds (they have start / already / end and residual phases).
pub const CONDITION_KINDS: [&str; 5] = [
   "field_condition",
   "side_condition",
   "status",
   "volatile",
   "weather",
];

/// Move phases (owner kind move).
pub const MOVE_PHASES: [&str; 7] = [
   "use",
   "target",
   "try_hit",
   "hit",
   "after_move",
   "land",
   "ai_score",
];

/// Phases that may suspend (yield / ask): move phases and condition residual hooks.
pub const YIELD_PHASES: [&str; 3] = ["after_move", "hit", "use"];

/// Condition hooks that may suspend.
pub const YIELD_HOOKS: [&str; 3] = ["field_residual", "residual", "side_residual"];

/// Move phases that never suspend but run as a step's unit of their own, so a step's budget is theirs (a delayed
/// hit's land phase, one unit of the end-of-turn delayed phase, works a whole hit out).
pub const UNIT_PHASES: [&str; 1] = ["land"];

/// Hooks the encounter primitives belong to (encounter_reroll: encounter_made only).
pub const ENCOUNTER_HOOKS: [&str; 2] = ["encounter", "encounter_made"];

/// The encounter hook without a creature: `target` is the holder's own record there, so writes through it are
/// refused (encounter_made's target is the creature made).
pub const ENCOUNTER_TARGETLESS_HOOK: &str = "encounter";

/// The hook whose handlers may run per foe (the first of PER_FOE_HOOKS; kept for its readers).
pub const PER_FOE_HOOK: &str = "switch_in";

/// The hooks whose handlers may be marked per_foe (try_switch, a foe's trap).
pub const PER_FOE_HOOKS: [&str; 2] = ["switch_in", "try_switch"];

/// The word marking a per-foe handler.
pub const PER_FOE_WORD: &str = "per_foe";

/// Owner kinds in the engine's order, with the list of a battle that names them.
pub const OWNER_KINDS: [(&str, Option<&str>); 9] = [
   ("move", Some("moves")),
   ("passive", Some("passives")),
   ("item", Some("items")),
   ("status", Some("statuses")),
   ("volatile", Some("volatiles")),
   ("weather", Some("weathers")),
   ("side_condition", Some("side_conditions")),
   ("field_condition", Some("field_conditions")),
   ("global", None),
];

/// A hook or move phase.
pub struct HookSpec {
   /// Its name.
   pub name: &'static str,
   /// The owner kinds that may handle it.
   pub owners: &'static [&'static str],
   /// What holder, other, user, target and value are in it.
   pub binds: &'static str,
   /// The range of its value; one without a value cannot be modified.
   pub value: Option<Range>,
   /// The verdicts its handlers may give (immune, block).
   pub results: &'static [&'static str],
   /// The engine's own draws around it.
   pub draws: &'static str,
   /// Whether its handlers may only read, modify and give verdicts.
   pub pure: bool,
}

/// Every hook and move phase, in the engine's order.
pub const HOOKS: [HookSpec; 39] = [
   HookSpec {
      name: "switch_in",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the battler that entered",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "switch_out",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the battler leaving (before resets)",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "faint",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the fainted battler, other = who caused it",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "turn_start",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = each active battler",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "before_move",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = user = the battler acting, move = its move; stop: turn lost",
      value: None,
      results: &[],
      draws: "sources in turn.effect_order",
      pure: false,
   },
   HookSpec {
      name: "used_move",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = user, after the move's costs were paid",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "before_accuracy",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = target, other = user",
      value: None,
      results: &["block"],
      draws: "the accuracy pipeline draws after it",
      pure: false,
   },
   HookSpec {
      name: "try_hit",
      owners: &[
         "move",
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = target, other = user",
      value: None,
      results: &["immune", "block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "before_damage",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = target, other = user, value = damage",
      value: Some((0, 65535)),
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "damaging_hit",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = target, other = user, value = damage dealt",
      value: Some((0, 65535)),
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "after_hit",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = user, other = target, value = dealt",
      value: Some((0, 65535)),
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "after_move",
      owners: &[
         "move",
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = user",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "set_status",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the battler getting a status, other = its source",
      value: None,
      results: &["block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "stage_change",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the battler, other = the source, value = delta",
      value: Some((-128, 127)),
      results: &["block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "update",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the battler whose HP changed",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "residual",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = each active battler, end of turn",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "order",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the battler, value = its turn-order key",
      value: Some((-2147483648, 2147483647)),
      results: &[],
      draws: "may draw (Quick Claw style)",
      pure: false,
   },
   HookSpec {
      name: "start",
      owners: &[
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
      ],
      binds: "condition-own: holder = the battler (side: one of the side), value = the turns asked for (0: its own)",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "already",
      owners: &[
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
      ],
      binds: "condition-own: the condition was already there (a side layer was added)",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "end",
      owners: &[
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
      ],
      binds: "condition-own: the condition ended",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "side_residual",
      owners: &["side_condition"],
      binds: "holder = each active battler of the side (turn order), end of turn",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "field_residual",
      owners: &["weather", "field_condition"],
      binds: "holder = each active battler (turn order), end of turn (the weather's before the battlers' residual)",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "use",
      owners: &["move"],
      binds: "move phase: holder = user = the move's user; may fail, lock, switch, use_move",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "target",
      owners: &["move"],
      binds: "move phase: holder = user; set_target chooses the target",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "hit",
      owners: &["move"],
      binds: "move phase per target: holder = user, target = the target; default `damage;`",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "try_start",
      owners: &[
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
      ],
      binds: "condition-own: about to start on holder (other = its source, value = the turns asked for); immune / block refuse it, fail fails the run that started it",
      value: None,
      results: &["immune", "block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "try_switch",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = the battler choosing to switch out or run away, value = it; per_foe: holder = each active foe of it, other = it; block: it cannot (say why); forced switches do not ask",
      value: None,
      results: &["block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "redirect",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = each active battler but the user (position order), other = user, target = the target the user's chosen single-target move picked, value = 255 (no claim); modify set BATTLER claims the move: the first valid claim wins",
      value: Some((0, 255)),
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "land",
      owners: &["move"],
      binds: "move phase: the move's pending effect (delay) lands at the end of a turn: holder = user = who used it, target = the battler at the position, value = the stored amount",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "use_field",
      owners: &["item"],
      binds: "out of battle (a field context): holder = the party member the item is used on (its record as a battler; none for target none), move = the chosen move slot's move (target move_slot); fail: no effect, the item stays",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "use_battle",
      owners: &["item"],
      binds: "the battle's Item action (G3): holder = the target (member or battler), other = the user's active battler; fail: no effect",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "ai_score",
      owners: &[
         "move",
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "the AI scores a move: user = the AI's battler, target = the move's target, holder = the user (the move's own handler, its owners) then the target (its owners; other = the user), value = the score so far; modify changes it, block vetoes the move; move none: a switching rule asks what switching out is worth (value 0 in; it switches when that beats the best move)",
      value: Some((-2147483648, 2147483647)),
      results: &["block"],
      draws: "",
      pure: true,
   },
   HookSpec {
      name: "weather_changed",
      owners: &[
         "passive",
         "item",
         "status",
         "volatile",
         "weather",
         "side_condition",
         "field_condition",
         "global",
      ],
      binds: "holder = each active battler (position order), other = who changed the weather, value = the weather acting now (255: none; a suppressed weather reads none)",
      value: Some((0, 255)),
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "encounter",
      owners: &["passive", "item", "global"],
      binds: "out of battle, before the pick: holder = user = the party's lead (a field context; the game's global rules, then its passive, then its held item), value = the method rolling; encounter_rate / encounter_levels / encounter_level_bias / encounter_skip_below / encounter_type / encounter_field change the roll, block: no encounter",
      value: Some((0, 15)),
      results: &["block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "encounter_made",
      owners: &["passive", "item", "global"],
      binds: "out of battle, after the pick, before the battle: holder = user = the lead, target = other = the creature made (its record: `target.role(NAME) = ...` writes it), value = its level; encounter_reroll picks another, block: no encounter",
      value: Some((0, 255)),
      results: &["block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "steps",
      owners: &["passive", "item", "status", "global"],
      binds: "out of battle, every N steps: holder = user = target = each party member (a field context; the game's global rules, then its status, its passive, its held item), value = the step effect running (`field.step_effect == NAME`); resource writes (`holder.resource(hp) -= 1`: out of battle the member is on no position, damage_hp needs one), restore, cure and role writes change the member, the effect's damage rule keeps it at 1 or lets it faint; fail / block end its owner's run",
      value: Some((0, 15)),
      results: &["block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "combine",
      owners: &["global"],
      binds: "out of battle, a combination: holder = user = target = the result (a field context; its record as a battler), input.0 / input.ROLE = the inputs (read only), value = the method (`field.combine_method == NAME`), field.combine_inputs = their count, field.combine_item(ROLE) = the item given to an item slot (none: left empty); a role write on an input lasts when its slot's afterwards is `changed`; role writes and the inherit primitives write the result's record (inherit ROLE from input.X, inherit_pick ROLE N, inherit_odds ROLE from input.X N D, inherit_add ROLE AMOUNT); fail / block refuse the combination",
      value: Some((0, 15)),
      results: &["block"],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "hatch",
      owners: &["passive", "item", "global"],
      binds: "out of battle, an egg cycle: holder = user = target = each party member that is not an egg (a field context; the game's global rules, then its passive, then its held item), value = the steps each egg's hatch counter loses this run (the egg cycle's every); modify changes it (`modify by 2`: hatching twice as fast); the largest answer of the members counts",
      value: Some((0, 65535)),
      results: &[],
      draws: "",
      pure: false,
   },
   HookSpec {
      name: "recruited",
      owners: &["item"],
      binds: "a recruit with this item succeeded (G3, D-51): holder = the recruited creature (its new record: `holder.role(NAME) = ...` writes it; restore / cure carry over), other = the user's battler; runs before the record goes to the party or the boxes",
      value: None,
      results: &[],
      draws: "",
      pure: false,
   },
];

/// Points an effect source may name when the battle lists none, with the range of their value.
pub const POINTS: [(&str, (i64, i64)); 10] = [
   ("power", (0, 0xffff)),
   ("move_type", (0, 0xff)),
   ("accuracy", (0, 0xffff)),
   ("evasion", (0, 0xffff)),
   ("crit", (0, 0xff)),
   ("damage", (0, 0xffff)),
   ("speed", (0, 0xffff)),
   ("offense", (0, 0xffff)),
   ("defense", (0, 0xffff)),
   ("priority", (-128, 127)),
];

/// The number of a hook.
pub fn hook_index(name: &str) -> Option<usize> {
   HOOKS.iter().position(|hook| hook.name == name)
}

/// A hook by name.
pub fn hook(name: &str) -> Option<&'static HookSpec> {
   hook_index(name).map(|index| &HOOKS[index])
}

/// The number of an owner kind.
pub fn owner_kind_index(kind: &str) -> Option<usize> {
   OWNER_KINDS.iter().position(|(name, _)| *name == kind)
}

/// The list of a battle that names the owners of a kind; global owners have none.
pub fn owner_list(kind: &str) -> Option<&'static str> {
   OWNER_KINDS[owner_kind_index(kind)?].1
}

/// Whether owners of a kind are conditions: they start, end and have residual hooks.
pub fn is_condition_kind(kind: &str) -> bool {
   CONDITION_KINDS.contains(&kind)
}
