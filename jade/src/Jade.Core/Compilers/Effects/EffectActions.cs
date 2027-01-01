using static Jade.Core.Compilers.Effects.EffectHooks;

namespace Jade.Core.Compilers.Effects;

/// <summary>What a part of an action is.</summary>
internal enum PartKind
{
   Subject, Side, Id, OptionalId, Expression, OptionalExpression, Expressions, Flags, Mode, ValueAfterWord,
   SubjectAfterWord, IdAfterWord,
}

/// <summary>A part of an action.</summary>
/// <param name="field">Its key in the syntax tree; empty for flags.</param>
/// <param name="kind">What it is.</param>
/// <param name="list">The list its name is from.</param>
/// <param name="word">The word before it.</param>
/// <param name="choices">Its flags or modes.</param>
/// <param name="usual">The mode where nothing is said.</param>
internal sealed record ActionPart(string field, PartKind kind, string list = "", string word = "",
                                  IReadOnlyList<string>? choices = null, string? usual = null);

/// <summary>An action effect logic can take.</summary>
/// <param name="name">Its word.</param>
/// <param name="parts">What follows it.</param>
/// <param name="op">Its instruction, or null for one with several.</param>
/// <param name="events">The events it makes itself.</param>
/// <param name="triggers">The hooks it runs; "own:LIST:HOOK" for those of what it starts or ends.</param>
internal sealed record ActionSpec(string name, IReadOnlyList<ActionPart> parts, string? op, int events,
                                  IReadOnlyList<string> triggers);

/// <summary>The actions of effect logic.</summary>
internal static class EffectActions
{
   /// <summary>The changes of a value, by number.</summary>
   public static readonly IReadOnlyList<string> MODIFY_MODES = ["by", "add", "set"];

   /// <summary>The ways to switch, by number.</summary>
   public static readonly IReadOnlyList<string> SWITCH_MODES = ["pass", "ask", "random"];

   /// <summary>What can be asked for, by number.</summary>
   public static readonly IReadOnlyList<string> ASK_KINDS = ["switch_target", "learn_move", "choice"];

   /// <summary>The ways to inherit, by number.</summary>
   public static readonly IReadOnlyList<string> INHERIT_KINDS =
      ["inherit", "inherit_pick", "inherit_odds", "inherit_add"];

   /// <summary>The changes of an encounter, by number.</summary>
   public static readonly IReadOnlyList<string> ENCOUNTER_KINDS =
   [
      "encounter_rate", "encounter_levels", "encounter_level_bias", "encounter_skip_below", "encounter_type",
      "encounter_field", "encounter_reroll",
   ];

   /// <summary>Functions with the fewest and most values they take.</summary>
   public static readonly OrderedDictionary<string, (int least, int most)> FUNCTIONS = new()
   {
      ["min"] = (2, 2), ["max"] = (2, 2), ["clamp"] = (3, 3), ["abs"] = (1, 1), ["pick"] = (2, 9), ["scale"] = (2, 2),
      ["chance"] = (2, 2), ["between"] = (2, 2), ["rand"] = (1, 1), ["is_foe"] = (2, 2), ["is_ally"] = (2, 2),
      ["odds"] = (2, 4),
   };

   /// <summary>The functions that draw a random number.</summary>
   public static readonly IReadOnlySet<string> DRAWING = new HashSet<string> { "chance", "between", "rand", "odds" };

   /// <summary>The words of the statements.</summary>
   public static readonly IReadOnlySet<string> STATEMENT_WORDS = new HashSet<string>
   {
      "let", "if", "else", "chance", "repeat", "max", "for", "in", "call", "yield", "stop", "fail", "return", "ask",
      "into", "on", "point", "sub", "tags", "when", "and", "or", "not",
   };

   /// <summary>The events of a request.</summary>
   public const int ASK_EVENTS = 1;

   private const int RECRUIT_EVENTS = 20;
   private const int TRANSFORM_EVENTS = 6;
   private const string QUIET = "quiet";
   private static readonly ActionPart who = new("who", PartKind.Subject);
   private static readonly ActionPart amount = value("amount");
   private static readonly ActionPart turns = new("turns", PartKind.OptionalExpression);

   /// <summary>The actions by their words.</summary>
   public static readonly OrderedDictionary<string, ActionSpec> ALL = new(new[]
   {
      action("damage", [], null, 4, "before_damage", "damaging_hit", "after_hit", "update", "faint"),
      action("damage_hp", [who, amount, flags("typed", QUIET, "no_faint_check")], "DamageHp", 2, "before_damage",
             "update", "faint"),
      action("self_hit", [value("power")], "SelfHit", 3, "update", "faint"),
      action("heal", [who, amount], "Heal", 1, "update"),
      action("inflict", [who, id("status", "statuses"), flags(QUIET)], "Inflict", 2, "own:statuses:try_start",
             "set_status", "own:statuses:start"),
      action("cure", [who, flags(QUIET)], "Cure", 1, "own:statuses:end"),
      action("stage", [who, id("stage", "stages"), value("delta"), flags(QUIET, "silent")], "Stage", 1,
             "stage_change"),
      action("vol_on", [who, id("volatile", "volatiles"), turns], "VolOn", 1, "own:volatiles:try_start",
             "own:volatiles:start"),
      action("vol_off", [who, id("volatile", "volatiles")], "VolOff", 1, "own:volatiles:end"),
      action("side_on", [side(), id("condition", "side_conditions"), turns, flags("add_layer")], "SideOn", 1,
             "own:side_conditions:try_start", "own:side_conditions:start"),
      action("side_off", [side(), id("condition", "side_conditions")], "SideOff", 1, "own:side_conditions:end"),
      action("field_on", [id("condition", "field_conditions"), turns], "FieldOn", 1, "own:field_conditions:try_start",
             "own:field_conditions:start"),
      action("field_off", [id("condition", "field_conditions")], "FieldOff", 1, "own:field_conditions:end"),
      action("weather", [id("weather", "weathers"), turns], "Weather", 2, "own:weathers:try_start",
             "own:weathers:end", "own:weathers:start"),
      action("switch", [who, mode("ask", "pass", "ask", "random")], null, 4, "switch_out", "switch_in"),
      action("lock", [who, flags("free")], "Lock"), action("unlock", [who], "Unlock"),
      action("use_move", [who, value("move"), new("unless", PartKind.IdAfterWord, "move_flags", "unless")], "UseMove"),
      action("set_target", [value("who")], "SetTarget"), action("credit", [amount], "Credit"),
      action("consume_item", [who], "ConsumeItem", 1), action("set_item", [who, value("item")], "SetItem", 1),
      action("set_passive", [who, value("passive")], "SetPassive", 1),
      action("set_types", [who, new("types", PartKind.Expressions)], "SetTypes", 1),
      action("modify", [mode(null, "by", "add", "set"), value("value")], null),
      action("immune", [new("heal", PartKind.ValueAfterWord, word: "heal")], null, 1, "update"),
      action("block", [new("text", PartKind.OptionalId, "texts")], null, 1),
      action("text", [id("text", "texts")], "Text", 1),
      action("say",
             [
                id("msg", "messages"), new("at", PartKind.SubjectAfterWord, word: "at"),
                new("about", PartKind.SubjectAfterWord, word: "about"),
                new("value", PartKind.ValueAfterWord, word: "value"),
             ], "Say", 1),
      action("announce", [], "Announce", 1), action("cue", [id("cue", "cues")], "Cue", 1),
      action("restore",
             [
                who, id("resource", "resources"), new("amount", PartKind.OptionalExpression), flags("every_slot"),
             ], "Restore", 1, "update"),
      action("raise", [who, id("resource", "resources"), amount, flags("every_slot")], "Raise", 1),
      action("reset_stages", [who], "ResetStages"), action("delay", [who, amount, value("turns")], "Delay"),
      action("delay_hit", [who, value("turns"), id("hit", "delayed_hits")], "DelayHit"),
      action("absorb", [], "Absorb"), action("reward", [amount], "Reward"), action("end_battle", [], "EndBattle", 1),
      action("teach", [who, value("move")], "Teach", 1),
      action("recruit", [who, value("bonus"), new("rate", PartKind.ValueAfterWord, word: "rate")], "Recruit",
             RECRUIT_EVENTS, RECRUITED),
      action("keep_item", [], "KeepItem"), action("form", [who, id("form", "forms")], "Form", 2),
      action("transform", [who], "Transform", TRANSFORM_EVENTS),
      action("train", [who, id("stat", "stats"), amount], "Train", 1),
      action("encounter_rate", [value("n"), value("d")], "Encounter"),
      action("encounter_levels", [value("lo"), value("hi")], "Encounter"),
      action("encounter_level_bias", [amount], "Encounter"),
      action("encounter_skip_below", [value("level")], "Encounter"),
      action("encounter_type", [id("type", "types"), value("n"), value("d")], "Encounter"),
      action("encounter_field", [id("field", "species_fields"), value("value"), value("n"), value("d")], "Encounter"),
      action("encounter_reroll", [], "Encounter"),
      action("field_effect", [mode(null, "start"), id("effect", "field_effects"), amount], "FieldEffect"),
      action("inherit", [id("role", "roles"), from()], "Inherit"),
      action("inherit_pick", [id("role", "roles"), value("count")], "Inherit"),
      action("inherit_odds", [id("role", "roles"), from(), value("n"), value("d")], "Inherit"),
      action("inherit_add", [id("role", "roles"), amount], "Inherit"),
   }.Select(one => KeyValuePair.Create(one.name, one)));

   private static ActionSpec action(string name, IReadOnlyList<ActionPart> parts, string? op, int events = 0,
                                    params IReadOnlyList<string> triggers)
   {
      return new ActionSpec(name, parts, op, events, triggers);
   }

   private static ActionPart value(string field) => new(field, PartKind.Expression);

   private static ActionPart id(string field, string list) => new(field, PartKind.Id, list);

   private static ActionPart side() => new("side", PartKind.Side);

   private static ActionPart from() => new("from", PartKind.SubjectAfterWord, word: "from");

   private static ActionPart flags(params IReadOnlyList<string> names) => new("", PartKind.Flags, choices: names);

   private static ActionPart mode(string? usual, params IReadOnlyList<string> names)
   {
      return new ActionPart("mode", PartKind.Mode, choices: names, usual: usual);
   }
}
