using Jade.Core.Compilers.Rulesets;
using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>Something effect logic can read.</summary>
/// <param name="name">The engine's name of it, or null for one read in its own way.</param>
/// <param name="kind">What its value is.</param>
/// <param name="argument">The list its argument is from, or null.</param>
/// <param name="range">Its values.</param>
/// <param name="writable">Whether logic can write it.</param>
/// <param name="has">What "has" asks for, or null.</param>
internal sealed record RefSpec(string? name, string kind, string? argument, Bounds range, bool writable, string? has);

/// <summary>What effect logic can read, by who has it.</summary>
internal static class EffectRefs
{
   /// <summary>The engine's names, by number.</summary>
   public static readonly IReadOnlyList<string> REFS = words(
      """
      hp max_hp level stat stage status status_counter status_aux counter word type passive item species last_move
      taken_amount taken_from taken_move taken_category taken_turn position side party species_field alive can_switch
      move_type move_category move_power move_accuracy move_priority move_base move_field weather_id weather_turns
      field_turns side_turns side_layers side_active turn hits crit battler value dealt move owner acted locked resource
      resource_max move_cost targeted_by delayed_turns human unowned gene player_side absorbed field_effect_active
      field_effect_remaining encounter_method map_kind battle_kind time_of_day caught base_stat combine_item
      """);

   /// <summary>What "has" can ask for, by number.</summary>
   public static readonly IReadOnlyList<string> HAS_KINDS =
      ["status", "volatile", "tag", "type", "move_flag", "side_cond", "field_cond"];

   /// <summary>The words for the creatures of a run, by number.</summary>
   public static readonly IReadOnlyList<string> BATTLERS = ["holder", "other", "user", "target"];

   /// <summary>The sets a loop can go through, by number.</summary>
   public static readonly IReadOnlyList<string> BATTLER_SETS = ["foes", "adjacent_foes", "allies", "others", "all"];

   /// <summary>The word for a creature of a combination.</summary>
   public const string INPUT = "input";

   /// <summary>The word for no value.</summary>
   public const string NONE = "none";

   /// <summary>The field that asks for a transformation.</summary>
   public const string TRANSFORMS_WITH = "transforms_with";

   /// <summary>The field that is the running step effect.</summary>
   public const string STEP_EFFECT = "step_effect";

   /// <summary>The field that is the way of combining.</summary>
   public const string COMBINE_METHOD = "combine_method";

   /// <summary>The field that counts what is combined.</summary>
   public const string COMBINE_INPUTS = "combine_inputs";

   /// <summary>The list of the item slots of combinations.</summary>
   public const string COMBINE_ITEMS = "combine_items";

   /// <summary>The kind of a value that is a creature.</summary>
   public const string BATTLER = "battler";

   /// <summary>The kind of a value that is a number.</summary>
   public const string INT = "int";

   /// <summary>The kind of a value that is yes or no.</summary>
   public const string BOOL = "bool";

   private const string BYTE = "byte";
   private static readonly Bounds byte_range = new(0, MAX_ID8);
   private static readonly Bounds word_range = new(0, U16_MAX);
   private static readonly Bounds signed_range = new(sbyte.MinValue, sbyte.MaxValue);
   private static readonly Bounds nibble_range = new(0, MAX_NIBBLE);

   /// <summary>What a creature has.</summary>
   public static readonly OrderedDictionary<string, RefSpec> OF_BATTLER = new()
   {
      ["hp"] = of("hp"), ["max_hp"] = of("max_hp"), ["level"] = of("level", BYTE), ["stat"] = with("stat", "stats"),
      ["stage"] = with("stage", "stages", signed_range), ["status"] = of("status", "status", byte_range),
      ["status_counter"] = of("status_counter", BYTE) with { writable = true },
      ["status_aux"] = of("status_aux", BYTE) with { writable = true },
      ["counter"] = with("counter", "counters", byte_range) with { writable = true },
      ["word"] = with("word", "words") with { writable = true },
      ["type"] = new("type", "type", "index", byte_range, false, null),
      ["passive"] = of("passive", "passive", byte_range), ["item"] = of("item", "item"),
      ["species"] = of("species", "species"), ["last_move"] = of("last_move", "move"),
      ["taken.amount"] = of("taken_amount"),
      ["taken.from"] = of("taken_from", BATTLER, new Bounds(0, MAX_BATTLERS - 1)),
      ["taken.move"] = of("taken_move", "move"), ["taken.category"] = of("taken_category", "category", byte_range),
      ["taken.turn"] = of("taken_turn"), ["position"] = of("position", INT, new Bounds(0, MAX_POSITIONS - 1)),
      ["side"] = of("side", INT, new Bounds(0, MAX_SIDES - 1)),
      ["party"] = of("party", INT, new Bounds(0, MAX_PARTIES - 1)),
      ["species_field"] = with("species_field", "species_fields"), ["alive"] = of("alive", BOOL),
      ["can_switch"] = of("can_switch", BOOL), ["acted"] = of("acted", BOOL), ["locked"] = of("locked", BOOL),
      ["has"] = asks("has", ANY), ["has_type"] = asks("types", "type"),
      ["role"] = new(null, INT, "roles", new Bounds(0, int.MaxValue), false, null),
      ["resource"] = with("resource", "resources") with { writable = true },
      ["resource_max"] = with("resource_max", "resources"), ["targeted_by"] = of("targeted_by", "move"),
      ["delayed_turns"] = of("delayed_turns", BYTE), ["human"] = of("human", BOOL), ["unowned"] = of("unowned", BOOL),
      ["player_side"] = of("player_side", BOOL), ["gene"] = with("gene", "stats", byte_range),
      ["caught"] = of("caught", BOOL), ["base"] = with("base_stat", "stats"),
      [TRANSFORMS_WITH] = new(null, BOOL, "items", Bounds.BOOL, false, null),
   };

   /// <summary>What the move has.</summary>
   public static readonly OrderedDictionary<string, RefSpec> OF_MOVE = new()
   {
      ["type"] = of("move_type", "type", byte_range), ["category"] = of("move_category", "category", byte_range),
      ["power"] = of("move_power"), ["accuracy"] = of("move_accuracy"),
      ["priority"] = of("move_priority", INT, signed_range), ["base"] = with("move_base", "resources", byte_range),
      ["cost"] = with("move_cost", "resources"), ["field"] = with("move_field", "move_fields"),
      ["has"] = asks("move_flags", "move_flag"),
   };

   /// <summary>What the field has.</summary>
   public static readonly OrderedDictionary<string, RefSpec> OF_FIELD = new()
   {
      ["weather"] = of("weather_id", "weather", byte_range), ["weather_turns"] = of("weather_turns", BYTE),
      ["turns"] = with("field_turns", "field_conditions", byte_range),
      ["has"] = asks("field_conditions", "field_cond"),
      ["effect_active"] = new("field_effect_active", BOOL, "field_effects", Bounds.BOOL, false, null),
      ["effect_remaining"] = with("field_effect_remaining", "field_effects"),
      [STEP_EFFECT] = of("value", STEP_EFFECT, nibble_range),
      [COMBINE_METHOD] = of("value", COMBINE_METHOD, nibble_range),
      [COMBINE_INPUTS] = of("dealt", INT, new Bounds(0, MAX_COMBINE_INPUTS)),
      ["combine_item"] = new("combine_item", "item", COMBINE_ITEMS, word_range, false, null),
      ["encounter_method"] = of("encounter_method", "encounter_method", byte_range),
      ["map_kind"] = of("map_kind", "map_kind", byte_range),
      ["battle_kind"] = of("battle_kind", "battle_kind", byte_range),
      ["time_of_day"] = of("time_of_day", "time_of_day", byte_range),
   };

   /// <summary>What a side has.</summary>
   public static readonly OrderedDictionary<string, RefSpec> OF_SIDE = new()
   {
      ["turns"] = with("side_turns", "side_conditions", byte_range),
      ["layers"] = with("side_layers", "side_conditions", byte_range),
      ["active_count"] = of("side_active", INT, new Bounds(0, MAX_POSITIONS)),
      ["has"] = asks("side_conditions", "side_cond"),
   };

   /// <summary>What the run has.</summary>
   public static readonly OrderedDictionary<string, RefSpec> GLOBAL = new()
   {
      ["turn"] = of("turn"), ["hits"] = of("hits", BYTE), ["crit"] = of("crit", BOOL),
      ["absorbed"] = of("absorbed", BOOL), ["value"] = of("value", INT, Bounds.INT32),
      ["dealt"] = of("dealt", INT, new Bounds(0, int.MaxValue)), ["move"] = of("move", "move"), ["owner"] = of("owner"),
   };

   /// <summary>The kinds of values that are names, with the lists they are from.</summary>
   public static readonly OrderedDictionary<string, string> VALUE_KINDS = new()
   {
      ["type"] = "types", ["category"] = "categories", ["status"] = "statuses", ["weather"] = "weathers",
      ["move"] = "moves", ["item"] = "items", ["passive"] = "passives", ["species"] = "species",
      [STEP_EFFECT] = "step_effects", [COMBINE_METHOD] = "combine_methods", ["encounter_method"] = "encounter_methods",
      ["map_kind"] = "map_kinds", ["battle_kind"] = "battle_kinds", ["time_of_day"] = "times_of_day",
   };

   /// <summary>The value of "none" by kind.</summary>
   public static readonly OrderedDictionary<string, int> NONE_VALUES = new()
   {
      ["move"] = U16_MAX, ["item"] = U16_MAX, ["species"] = U16_MAX, ["type"] = MAX_ID8, ["category"] = MAX_ID8,
      ["status"] = MAX_ID8, ["weather"] = MAX_ID8, ["passive"] = MAX_ID8, ["encounter_method"] = MAX_ID8,
      ["map_kind"] = MAX_ID8, ["battle_kind"] = MAX_ID8,
   };

   /// <summary>What "has" of a creature looks a name up in, in order.</summary>
   public static readonly IReadOnlyList<(string kind, string list)> HAS_LISTS =
      [("volatile", "volatiles"), ("tag", "tags"), ("status", "statuses")];

   /// <summary>The kind of "has" that finds out itself what a name is.</summary>
   public const string ANY = "?";

   /// <summary>The table behind the first word of a ref with several.</summary>
   public static OrderedDictionary<string, RefSpec> table_of(string head)
   {
      return head switch { "move" => OF_MOVE, "field" => OF_FIELD, "side" => OF_SIDE, _ => OF_BATTLER };
   }

   /// <summary>The words of a text.</summary>
   public static IReadOnlyList<string> words(string text)
   {
      return text.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);
   }

   private static RefSpec of(string name, string kind = INT, Bounds? range = null)
   {
      Bounds usual = kind switch { BOOL => Bounds.BOOL, BYTE => byte_range, _ => word_range };
      return new RefSpec(name, kind == BYTE ? INT : kind, null, range ?? usual, false, null);
   }

   private static RefSpec with(string name, string list, Bounds? range = null)
   {
      return new RefSpec(name, INT, list, range ?? word_range, false, null);
   }

   private static RefSpec asks(string list, string what) => new(null, BOOL, list, Bounds.BOOL, false, what);
}
