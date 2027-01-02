/// A moment effect code may run at: a hook, or a phase of a move.
public struct EffectHook
{
   public let name: String

   /// The kinds of owner that may have it.
   public let owners: Set<String>

   /// What the code's words mean there.
   public let binds: String

   /// The value it may change, or nil.
   public let value: ValueRange?

   /// The verdicts it may give.
   public let results: Set<String>

   /// The random numbers the engine draws around it.
   public let draws: String

   /// Whether it may only read, for a choice of an opponent.
   public let is_pure: Bool

   init(_ name: String, _ owners: Set<String>, _ binds: String, value: ValueRange? = nil, results: Set<String> = [],
        draws: String = "", is_pure: Bool = false)
   {
      self.name = name
      self.owners = owners
      self.binds = binds
      self.value = value
      self.results = results
      self.draws = draws
      self.is_pure = is_pure
   }
}

/// The hooks of the effect language (the engine's tools/effect_compiler.py, HOOKS).
public enum EffectHooks
{
   private static let CONDITION_KINDS = EffectLanguage.CONDITION_KINDS
   private static let BATTLER_KINDS = EffectLanguage.BATTLER_KINDS
   private static let DAMAGE_RANGE = EffectLanguage.WORD_RANGE

   /// The numbers of encounter methods, step effects and combination methods.
   private static let KINDS_RANGE = ValueRange(0, 15)

   public static let STEPS = "steps"
   public static let COMBINE = "combine"
   public static let RECRUITED = "recruited"

   /// Hooks of a roll for an encounter.
   static let ENCOUNTER_HOOKS: Set = ["encounter", "encounter_made"]

   /// The phases of a move.
   public static let MOVE_PHASES = ["use", "target", "try_hit", "hit", "after_move", "land", "ai_score"]

   /// Phases and hooks that may wait.
   public static let YIELD_PHASES: Set = ["after_move", "hit", "use"]
   public static let YIELD_HOOKS: Set = ["field_residual", "residual", "side_residual"]

   /// Phases that never wait but are a step of their own.
   static let UNIT_PHASES: Set = ["land"]

   /// The mark of a handler that runs for each foe, and the hooks that may have it.
   public static let PER_FOE_WORD = "per_foe"
   public static let PER_FOE_HOOKS = ["switch_in", "try_switch"]

   /// Every hook, in the order of their numbers.
   public static let ALL: [EffectHook] = [
      EffectHook("switch_in", BATTLER_KINDS, "holder = the battler that entered"),

      EffectHook("switch_out", BATTLER_KINDS, "holder = the battler leaving (before resets)"),

      EffectHook("faint", BATTLER_KINDS, "holder = the fainted battler, other = who caused it"),

      EffectHook("turn_start", BATTLER_KINDS, "holder = each active battler"),

      EffectHook("before_move", BATTLER_KINDS, "holder = user = the battler acting, move = its move; stop: turn lost",
                 draws: "sources in turn.effect_order"),

      EffectHook("used_move", BATTLER_KINDS, "holder = user, after the move's costs were paid"),

      EffectHook("before_accuracy", BATTLER_KINDS, "holder = target, other = user",
                 results: ["block"], draws: "the accuracy pipeline draws after it"),

      EffectHook("try_hit", BATTLER_KINDS.union(["move"]), "holder = target, other = user",
                 results: ["block", "immune"]),

      EffectHook("before_damage", BATTLER_KINDS, "holder = target, other = user, value = damage", value: DAMAGE_RANGE),

      EffectHook("damaging_hit", BATTLER_KINDS, "holder = target, other = user, value = damage dealt",
                 value: DAMAGE_RANGE),

      EffectHook("after_hit", BATTLER_KINDS, "holder = user, other = target, value = dealt", value: DAMAGE_RANGE),

      EffectHook("after_move", BATTLER_KINDS.union(["move"]), "holder = user"),

      EffectHook("set_status", BATTLER_KINDS, "holder = the battler getting a status, other = its source",
                 results: ["block"]),

      EffectHook("stage_change", BATTLER_KINDS, "holder = the battler, other = the source, value = delta",
                 value: EffectLanguage.INT8, results: ["block"]),

      EffectHook("update", BATTLER_KINDS, "holder = the battler whose HP changed"),

      EffectHook("residual", BATTLER_KINDS, "holder = each active battler, end of turn"),

      EffectHook("order", BATTLER_KINDS, "holder = the battler, value = its turn-order key",
                 value: EffectLanguage.INT32, draws: "may draw (Quick Claw style)"),

      EffectHook("start", CONDITION_KINDS, "condition-own: holder = the battler (side: one of the side), value " +
                 "= the turns asked for (0: its own)"),

      EffectHook("already", CONDITION_KINDS, "condition-own: the condition was already there (a side layer was added)"),

      EffectHook("end", CONDITION_KINDS, "condition-own: the condition ended"),

      EffectHook("side_residual", ["side_condition"], "holder = each active battler of the side (turn order), " +
                 "end of turn"),

      EffectHook("field_residual", ["field_condition", "weather"], "holder = each active battler (turn order), " +
                 "end of turn (the weather's before the battlers' residual)"),

      EffectHook("use", ["move"], "move phase: holder = user = the move's user; may fail, lock, switch, use_move"),

      EffectHook("target", ["move"], "move phase: holder = user; set_target chooses the target"),

      EffectHook("hit", ["move"], "move phase per target: holder = user, target = the target; default `damage;`"),

      EffectHook("try_start", CONDITION_KINDS, "condition-own: about to start on holder (other = its source, " +
                 "value = the turns asked for); immune / block refuse it, fail fails the run that started it",
                 results: ["block", "immune"]),

      EffectHook("try_switch", BATTLER_KINDS, "holder = the battler choosing to switch out or run away, value = " +
                 "it; per_foe: holder = each active foe of it, other = it; block: it cannot (say why); forced " +
                 "switches do not ask", results: ["block"]),

      EffectHook("redirect", BATTLER_KINDS, "holder = each active battler but the user (position order), other " +
                 "= user, target = the target the user's chosen single-target move picked, value = 255 (no " +
                 "claim); modify set BATTLER claims the move: the first valid claim wins",
                 value: EffectLanguage.BYTE_RANGE),

      EffectHook("land", ["move"], "move phase: the move's pending effect (delay) lands at the end of a turn: " +
                 "holder = user = who used it, target = the battler at the position, value = the stored amount"),

      EffectHook("use_field", ["item"], "out of battle (a field context): holder = the party member the item is " +
                 "used on (its record as a battler; none for target none), move = the chosen move slot's move " +
                 "(target move_slot); fail: no effect, the item stays"),

      EffectHook("use_battle", ["item"], "the battle's Item action (G3): holder = the target (member or " +
                 "battler), other = the user's active battler; fail: no effect"),

      EffectHook("ai_score", BATTLER_KINDS.union(["move"]), "the AI scores a move: user = the AI's battler, " +
                 "target = the move's target, holder = the user (the move's own handler, its owners) then the " +
                 "target (its owners; other = the user), value = the score so far; modify changes it, block " +
                 "vetoes the move; move none: a switching rule asks what switching out is worth (value 0 in; it " +
                 "switches when that beats the best move)",
                 value: EffectLanguage.INT32, results: ["block"], is_pure: true),

      EffectHook("weather_changed", BATTLER_KINDS, "holder = each active battler (position order), other = who " +
                 "changed the weather, value = the weather acting now (255: none; a suppressed weather reads " +
                 "none)", value: EffectLanguage.BYTE_RANGE),

      EffectHook("encounter", ["global", "item", "passive"], "out of battle, before the pick: holder = user = " +
                 "the party's lead (a field context; the game's global rules, then its passive, then its held " +
                 "item), value = the method rolling; encounter_rate / encounter_levels / encounter_level_bias / " +
                 "encounter_skip_below / encounter_type / encounter_field change the roll, block: no encounter",
                 value: KINDS_RANGE, results: ["block"]),

      EffectHook("encounter_made", ["global", "item", "passive"], "out of battle, after the pick, before the " +
                 "battle: holder = user = the lead, target = other = the creature made (its record: " +
                 "`target.role(NAME) = ...` writes it), value = its level; encounter_reroll picks another, " +
                 "block: no encounter", value: EffectLanguage.BYTE_RANGE, results: ["block"]),

      EffectHook("steps", ["global", "item", "passive", "status"], "out of battle, every N steps: holder = user " +
                 "= target = each party member (a field context; the game's global rules, then its status, its " +
                 "passive, its held item), value = the step effect running (`field.step_effect == NAME`); " +
                 "resource writes (`holder.resource(hp) -= 1`: out of battle the member is on no position, " +
                 "damage_hp needs one), restore, cure and role writes change the member, the effect's damage " +
                 "rule keeps it at 1 or lets it faint; fail / block end its owner's run",
                 value: KINDS_RANGE, results: ["block"]),

      EffectHook("combine", ["global"], "out of battle, a combination: holder = user = target = the result (a " +
                 "field context; its record as a battler), input.0 / input.ROLE = the inputs (read only), value " +
                 "= the method (`field.combine_method == NAME`), field.combine_inputs = their count, " +
                 "field.combine_item(ROLE) = the item given to an item slot (none: left empty); a role write on " +
                 "an input lasts when its slot's afterwards is `changed`; role writes and the inherit " +
                 "primitives write the result's record (inherit ROLE from input.X, inherit_pick ROLE N, " +
                 "inherit_odds ROLE from input.X N D, inherit_add ROLE AMOUNT); fail / block refuse the " +
                 "combination", value: KINDS_RANGE, results: ["block"]),

      EffectHook("hatch", ["global", "item", "passive"], "out of battle, an egg cycle: holder = user = target = " +
                 "each party member that is not an egg (a field context; the game's global rules, then its " +
                 "passive, then its held item), value = the steps each egg's hatch counter loses this run (the " +
                 "egg cycle's every); modify changes it (`modify by 2`: hatching twice as fast); the largest " +
                 "answer of the members counts", value: DAMAGE_RANGE),

      EffectHook("recruited", ["item"], "a recruit with this item succeeded (G3, D-51): holder = the recruited " +
                 "creature (its new record: `holder.role(NAME) = ...` writes it; restore / cure carry over), " +
                 "other = the user's battler; runs before the record goes to the party or the boxes"),
   ]

   private static let NUMBERS = Dictionary(uniqueKeysWithValues: ALL.enumerated().map { ($1.name, $0) })

   /// A hook's number, or nil when there is none of the name.
   public static func number(_ name: String) -> Int? { NUMBERS[name] }

   /// A hook by name.
   public static func hook(_ name: String) -> EffectHook? { NUMBERS[name].map { ALL[$0] } }
}
