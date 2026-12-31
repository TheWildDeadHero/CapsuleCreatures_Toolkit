using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>A moment effect logic runs at.</summary>
/// <param name="name">Its name.</param>
/// <param name="owners">The kinds of owners that can handle it.</param>
/// <param name="binds">What holder, other, user, target and value are.</param>
/// <param name="value">The values its value can have, or null when it has none.</param>
/// <param name="results">The verdicts it takes: immune, block.</param>
/// <param name="draws">When it draws random numbers.</param>
/// <param name="is_pure">Whether its handlers may only compute.</param>
internal sealed record HookSpec(string name, IReadOnlySet<string> owners, string binds, Bounds? value,
                                IReadOnlySet<string> results, string draws, bool is_pure);

/// <summary>The hooks and the kinds of owners.</summary>
internal static class EffectHooks
{
   /// <summary>The kinds of owners by number, with the lists they are in; the game's own rules are in none.</summary>
   public static readonly OrderedDictionary<string, string?> OWNER_KINDS = new()
   {
      [MOVE] = "moves", ["passive"] = "passives", ["item"] = "items", ["status"] = "statuses",
      ["volatile"] = "volatiles", ["weather"] = "weathers", ["side_condition"] = "side_conditions",
      ["field_condition"] = "field_conditions", [GLOBAL] = null,
   };

   /// <summary>The kinds that are conditions.</summary>
   public static readonly IReadOnlySet<string> CONDITION_KINDS =
      new HashSet<string> { "status", "volatile", "weather", "side_condition", "field_condition" };

   /// <summary>The kinds of which only one acts at a time.</summary>
   public static readonly IReadOnlySet<string> SINGLE_KINDS =
      new HashSet<string> { "passive", "item", "status", "weather" };

   /// <summary>The phases of a move.</summary>
   public static readonly IReadOnlyList<string> MOVE_PHASES =
      ["use", "target", "try_hit", "hit", "after_move", "land", "ai_score"];

   /// <summary>The phases of a move that can yield.</summary>
   public static readonly IReadOnlySet<string> YIELD_PHASES = new HashSet<string> { "use", "hit", "after_move" };

   /// <summary>The hooks of a condition that can yield.</summary>
   public static readonly IReadOnlySet<string> YIELD_HOOKS =
      new HashSet<string> { "residual", "side_residual", "field_residual" };

   /// <summary>The hooks a handler can take for each foe.</summary>
   public static readonly IReadOnlyList<string> PER_FOE_HOOKS = ["switch_in", "try_switch"];

   /// <summary>The mark of a handler that runs for each foe.</summary>
   public const string PER_FOE = "per_foe";

   /// <summary>The kind of the game's own rules.</summary>
   public const string GLOBAL = "global";

   /// <summary>The kind of moves.</summary>
   public const string MOVE = "move";

   /// <summary>The hook of a combination.</summary>
   public const string COMBINE = "combine";

   /// <summary>The hook of steps.</summary>
   public const string STEPS = "steps";

   /// <summary>The hook of a recruited creature.</summary>
   public const string RECRUITED = "recruited";

   /// <summary>The hook before a creature is met.</summary>
   public const string ENCOUNTER = "encounter";

   /// <summary>The hook after a creature is met.</summary>
   public const string ENCOUNTER_MADE = "encounter_made";

   private const string IMMUNE = "immune";
   private const string BLOCK = "block";
   private static readonly HashSet<string> of_battlers = [.. OWNER_KINDS.Keys.Where(kind => kind != MOVE)];
   private static readonly HashSet<string> of_any = [.. OWNER_KINDS.Keys];
   private static readonly HashSet<string> of_encounters = [GLOBAL, "passive", "item"];
   private static readonly HashSet<string> of_moves = [MOVE];
   private static readonly HashSet<string> of_items = ["item"];
   private static readonly Bounds damage = new(0, U16_MAX);
   private static readonly Bounds byte_range = new(0, MAX_ID8);
   private static readonly Bounds nibble = new(0, MAX_NIBBLE);

   /// <summary>The hooks, by number.</summary>
   public static readonly IReadOnlyList<HookSpec> HOOKS =
   [
      hook("switch_in", of_battlers, "holder = the battler that entered"),
      hook("switch_out", of_battlers, "holder = the battler leaving (before resets)"),
      hook("faint", of_battlers, "holder = the fainted battler, other = who caused it"),
      hook("turn_start", of_battlers, "holder = each active battler"),
      hook("before_move", of_battlers, "holder = user = the battler acting, move = its move; stop: turn lost",
           draws: "sources in turn.effect_order"),
      hook("used_move", of_battlers, "holder = user, after the move's costs were paid"),
      hook("before_accuracy", of_battlers, "holder = target, other = user", null, [BLOCK],
           "the accuracy pipeline draws after it"),
      hook("try_hit", of_any, "holder = target, other = user", null, [IMMUNE, BLOCK]),
      hook("before_damage", of_battlers, "holder = target, other = user, value = damage", damage),
      hook("damaging_hit", of_battlers, "holder = target, other = user, value = damage dealt", damage),
      hook("after_hit", of_battlers, "holder = user, other = target, value = dealt", damage),
      hook("after_move", of_any, "holder = user"),
      hook("set_status", of_battlers, "holder = the battler getting a status, other = its source", null, [BLOCK]),
      hook("stage_change", of_battlers, "holder = the battler, other = the source, value = delta",
           new Bounds(sbyte.MinValue, sbyte.MaxValue), [BLOCK]),
      hook("update", of_battlers, "holder = the battler whose HP changed"),
      hook("residual", of_battlers, "holder = each active battler, end of turn"),
      hook("order", of_battlers, "holder = the battler, value = its turn-order key", Bounds.INT32,
           draws: "may draw (Quick Claw style)"),
      hook("start", CONDITION_KINDS, "condition-own: holder = the battler (side: one of the side), value = the turns " +
                                     "asked for (0: its own)"),
      hook("already", CONDITION_KINDS, "condition-own: the condition was already there (a side layer was added)"),
      hook("end", CONDITION_KINDS, "condition-own: the condition ended"),
      hook("side_residual", new HashSet<string> { "side_condition" },
           "holder = each active battler of the side (turn order), end of turn"),
      hook("field_residual", new HashSet<string> { "weather", "field_condition" },
           "holder = each active battler (turn order), end of turn (the weather's before the battlers' residual)"),
      hook("use", of_moves, "move phase: holder = user = the move's user; may fail, lock, switch, use_move"),
      hook("target", of_moves, "move phase: holder = user; set_target chooses the target"),
      hook("hit", of_moves, "move phase per target: holder = user, target = the target; default `damage;`"),
      hook("try_start", CONDITION_KINDS, "condition-own: about to start on holder (other = its source, value = the " +
           "turns asked for); immune / block refuse it, fail fails the run that started it", null, [IMMUNE, BLOCK]),
      hook("try_switch", of_battlers, "holder = the battler choosing to switch out or run away, value = it; per_foe: " +
           "holder = each active foe of it, other = it; block: it cannot (say why); forced switches do not ask", null,
           [BLOCK]),
      hook("redirect", of_battlers, "holder = each active battler but the user (position order), other = user, " +
           "target = the target the user's chosen single-target move picked, value = 255 (no claim); modify set " +
           "BATTLER claims the move: the first valid claim wins", byte_range),
      hook("land", of_moves, "move phase: the move's pending effect (delay) lands at the end of a turn: holder = " +
                             "user " +
           "= who used it, target = the battler at the position, value = the stored amount"),
      hook("use_field", of_items, "out of battle (a field context): holder = the party member the item is used on " +
           "(its record as a battler; none for target none), move = the chosen move slot's move (target move_slot); " +
           "fail: no effect, the item stays"),
      hook("use_battle", of_items, "the battle's Item action (G3): holder = the target (member or battler), " +
           "other = the user's active battler; fail: no effect"),
      hook("ai_score", of_any, "the AI scores a move: user = the AI's battler, target = the move's target, holder = " +
           "the user (the move's own handler, its owners) then the target (its owners; other = the user), value = " +
           "the " +
           "score so far; modify changes it, block vetoes the move; move none: a switching rule asks what switching " +
           "out is worth (value 0 in; it switches when that beats the best move)", Bounds.INT32, [BLOCK],
           is_pure: true),
      hook("weather_changed", of_battlers, "holder = each active battler (position order), other = who changed the " +
           "weather, value = the weather acting now (255: none; a suppressed weather reads none)", byte_range),
      hook(ENCOUNTER, of_encounters, "out of battle, before the pick: holder = user = the party's lead (a field " +
           "context; the game's global rules, then its passive, then its held item), value = the method rolling; " +
           "encounter_rate / encounter_levels / encounter_level_bias / encounter_skip_below / encounter_type / " +
           "encounter_field change the roll, block: no encounter", nibble, [BLOCK]),
      hook(ENCOUNTER_MADE, of_encounters, "out of battle, after the pick, before the battle: holder = user = the " +
           "lead, target = other = the creature made (its record: `target.role(NAME) = ...` writes it), value = its " +
           "level; encounter_reroll picks another, block: no encounter", byte_range, [BLOCK]),
      hook(STEPS, new HashSet<string> { GLOBAL, "status", "passive", "item" }, "out of battle, every N steps: holder " +
           "= user = target = each party member (a field context; the game's global rules, then its status, its " +
           "passive, its held item), value = the step effect running (`field.step_effect == NAME`); resource writes " +
           "(`holder.resource(hp) -= 1`: out of battle the member is on no position, damage_hp needs one), restore, " +
           "cure and role writes change the member, the effect's damage rule keeps it at 1 or lets it faint; fail / " +
           "block end its owner's run", nibble, [BLOCK]),
      hook(COMBINE, new HashSet<string> { GLOBAL }, "out of battle, a combination: holder = user = target = the " +
           "result (a field context; its record as a battler), input.0 / input.ROLE = the inputs (read only), value " +
           "= " +
           "the method (`field.combine_method == NAME`), field.combine_inputs = their count, " +
           "field.combine_item(ROLE) " +
           "= the item given to an item slot (none: left empty); a role write on an input lasts when its slot's " +
           "afterwards is `changed`; role writes and the inherit primitives write the result's record (inherit ROLE " +
           "from input.X, inherit_pick ROLE N, inherit_odds ROLE from input.X N D, inherit_add ROLE AMOUNT); fail / " +
           "block refuse the combination", nibble, [BLOCK]),
      hook("hatch", of_encounters, "out of battle, an egg cycle: holder = user = target = each party member that is " +
           "not an egg (a field context; the game's global rules, then its passive, then its held item), value = the " +
           "steps each egg's hatch counter loses this run (the egg cycle's every); modify changes it (`modify by 2`: " +
           "hatching twice as fast); the largest answer of the members counts", damage),
      hook(RECRUITED, of_items, "a recruit with this item succeeded: holder = the recruited creature (its " +
           "new record: `holder.role(NAME) = ...` writes it; restore / cure carry over), other = the user's battler; " +
           "runs before the record goes to the party or the boxes"),
   ];

   private static readonly Dictionary<string, int> numbers =
      HOOKS.Index().ToDictionary(one => one.Item.name, one => one.Index);

   /// <summary>The points of a catalog that names none, with their values.</summary>
   public static readonly OrderedDictionary<string, Bounds> POINTS = new()
   {
      ["power"] = damage, ["move_type"] = byte_range, ["accuracy"] = damage, ["evasion"] = damage,
      ["crit"] = byte_range, ["damage"] = damage, ["speed"] = damage, ["offense"] = damage, ["defense"] = damage,
      ["priority"] = new(sbyte.MinValue, sbyte.MaxValue),
   };

   /// <summary>A hook's number, or -1.</summary>
   public static int number(string? name) => name is null ? -1 : numbers.GetValueOrDefault(name, -1);

   /// <summary>A hook by its name, or null.</summary>
   public static HookSpec? find(string? name) => number(name) is >= 0 and int index ? HOOKS[index] : null;

   private static HookSpec hook(string name, IReadOnlySet<string> owners, string binds, Bounds? value = null,
                                HashSet<string>? results = null, string draws = "", bool is_pure = false)
   {
      return new HookSpec(name, owners, binds, value, results ?? [], draws, is_pure);
   }
}
