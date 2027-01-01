/// The statements of the effect language that change something, by their signatures (the engine's
/// tools/effect_compiler.py, PRIMITIVES).
public enum EffectPrimitives
{
   /// A part of a statement, after its word.
   public enum Parameter
   {
      /// A battler, or a battler's side as side(battler).
      case subject(String)
      case side(String)

      case expression(String)
      case optional_expression(String)

      /// Expressions with commas between them.
      case expressions(String)

      /// A name of one of the structure's lists.
      case name(String, list: String)
      case optional_name(String, list: String)

      /// Words that may follow.
      case flags([String])

      /// One of several words, which may be left out when there is a default.
      case mode(String, missing: String?, [String])

      /// A word with something after it, which may be left out.
      case keyword_expression(String, word: String)
      case keyword_subject(String, word: String)
      case keyword_name(String, word: String, list: String)
   }

   /// Every such statement and its parts.
   public static let ALL: OrderedMap<String, [Parameter]> = OrderedMap([
      ("damage", []),
      ("damage_hp", [.subject("who"), .expression("amount"), .flags(["typed", "quiet", "no_faint_check"])]),
      ("self_hit", [.expression("power")]),
      ("heal", [.subject("who"), .expression("amount")]),
      ("inflict", [.subject("who"), .name("status", list: "statuses"), .flags(["quiet"])]),
      ("cure", [.subject("who"), .flags(["quiet"])]),
      ("stage", [.subject("who"), .name("stage", list: "stages"), .expression("delta"), .flags(["quiet", "silent"])]),
      ("vol_on", [.subject("who"), .name("volatile", list: "volatiles"), .optional_expression("turns")]),
      ("vol_off", [.subject("who"), .name("volatile", list: "volatiles")]),
      ("side_on", [.side("side"), .name("condition", list: "side_conditions"), .optional_expression("turns"),
                   .flags(["add_layer"])]),
      ("side_off", [.side("side"), .name("condition", list: "side_conditions")]),
      ("field_on", [.name("condition", list: "field_conditions"), .optional_expression("turns")]),
      ("field_off", [.name("condition", list: "field_conditions")]),
      ("weather", [.name("weather", list: "weathers"), .optional_expression("turns")]),
      ("switch", [.subject("who"), .mode("mode", missing: "ask", ["pass", "ask", "random"])]),
      ("lock", [.subject("who"), .flags(["free"])]),
      ("unlock", [.subject("who")]),
      ("use_move", [.subject("who"), .expression("move"),
                    .keyword_name("unless", word: "unless", list: "move_flags")]),
      ("set_target", [.expression("who")]),
      ("credit", [.expression("amount")]),
      ("consume_item", [.subject("who")]),
      ("set_item", [.subject("who"), .expression("item")]),
      ("set_passive", [.subject("who"), .expression("passive")]),
      ("set_types", [.subject("who"), .expressions("types")]),
      ("modify", [.mode("mode", missing: nil, ["by", "add", "set"]), .expression("value")]),
      ("immune", [.keyword_expression("heal", word: "heal")]),
      ("block", [.optional_name("text", list: "texts")]),
      ("text", [.name("text", list: "texts")]),
      ("say", [.name("msg", list: "messages"), .keyword_subject("at", word: "at"),
               .keyword_subject("about", word: "about"), .keyword_expression("value", word: "value")]),
      ("announce", []),
      ("cue", [.name("cue", list: "cues")]),
      ("restore", [.subject("who"), .name("resource", list: "resources"), .optional_expression("amount"),
                   .flags(["every_slot"])]),
      ("raise", [.subject("who"), .name("resource", list: "resources"), .expression("amount"),
                 .flags(["every_slot"])]),
      ("reset_stages", [.subject("who")]),
      ("delay", [.subject("who"), .expression("amount"), .expression("turns")]),
      ("delay_hit", [.subject("who"), .expression("turns"), .name("hit", list: "delayed_hits")]),
      ("absorb", []),
      ("reward", [.expression("amount")]),
      ("end_battle", []),
      ("teach", [.subject("who"), .expression("move")]),
      ("recruit", [.subject("who"), .expression("bonus"), .keyword_expression("rate", word: "rate")]),
      ("keep_item", []),
      ("form", [.subject("who"), .name("form", list: "forms")]),
      ("transform", [.subject("who")]),
      ("train", [.subject("who"), .name("stat", list: "stats"), .expression("amount")]),
      ("encounter_rate", [.expression("n"), .expression("d")]),
      ("encounter_levels", [.expression("lo"), .expression("hi")]),
      ("encounter_level_bias", [.expression("amount")]),
      ("encounter_skip_below", [.expression("level")]),
      ("encounter_type", [.name("type", list: "types"), .expression("n"), .expression("d")]),
      ("encounter_field", [.name("field", list: "species_fields"), .expression("value"), .expression("n"),
                           .expression("d")]),
      ("encounter_reroll", []),
      ("field_effect", [.mode("mode", missing: nil, ["start"]), .name("effect", list: "field_effects"),
                        .expression("amount")]),
      ("inherit", [.name("role", list: "roles"), .keyword_subject("from", word: "from")]),
      ("inherit_pick", [.name("role", list: "roles"), .expression("count")]),
      ("inherit_odds", [.name("role", list: "roles"), .keyword_subject("from", word: "from"), .expression("n"),
                        .expression("d")]),
      ("inherit_add", [.name("role", list: "roles"), .expression("amount")]),
   ])

   /// The instruction of each statement that has one of its own.
   static let OPERATIONS: [String: String] = [
      "damage_hp": "DamageHp", "self_hit": "SelfHit", "heal": "Heal", "inflict": "Inflict", "cure": "Cure",
      "stage": "Stage", "vol_on": "VolOn", "vol_off": "VolOff", "side_on": "SideOn", "side_off": "SideOff",
      "field_on": "FieldOn", "field_off": "FieldOff", "weather": "Weather", "lock": "Lock", "unlock": "Unlock",
      "use_move": "UseMove", "set_target": "SetTarget", "credit": "Credit", "consume_item": "ConsumeItem",
      "set_item": "SetItem", "set_passive": "SetPassive", "set_types": "SetTypes", "text": "Text", "say": "Say",
      "announce": "Announce", "cue": "Cue", "restore": "Restore", "raise": "Raise", "reset_stages": "ResetStages",
      "delay": "Delay", "reward": "Reward", "end_battle": "EndBattle", "teach": "Teach", "delay_hit": "DelayHit",
      "absorb": "Absorb", "recruit": "Recruit", "keep_item": "KeepItem", "form": "Form", "transform": "Transform",
      "train": "Train", "encounter_rate": "Encounter", "encounter_levels": "Encounter",
      "encounter_level_bias": "Encounter", "encounter_skip_below": "Encounter", "encounter_type": "Encounter",
      "encounter_field": "Encounter", "encounter_reroll": "Encounter", "field_effect": "FieldEffect",
      "inherit": "Inherit", "inherit_pick": "Inherit", "inherit_odds": "Inherit", "inherit_add": "Inherit"
   ]

   /// Most events of a statement, and the hooks it runs. "own:LIST:HOOK" is a hook of the condition it names.
   static let EVENTS: [String: (count: Int, triggers: [String])] = [
      "damage": (4, ["before_damage", "damaging_hit", "after_hit", "update", "faint"]),
      "damage_hp": (2, ["before_damage", "update", "faint"]),
      "self_hit": (3, ["update", "faint"]),
      "heal": (1, ["update"]),
      "inflict": (2, ["own:statuses:try_start", "set_status", "own:statuses:start"]),
      "cure": (1, ["own:statuses:end"]),
      "stage": (1, ["stage_change"]),
      "vol_on": (1, ["own:volatiles:try_start", "own:volatiles:start"]),
      "vol_off": (1, ["own:volatiles:end"]),
      "side_on": (1, ["own:side_conditions:try_start", "own:side_conditions:start"]),
      "side_off": (1, ["own:side_conditions:end"]),
      "field_on": (1, ["own:field_conditions:try_start", "own:field_conditions:start"]),
      "field_off": (1, ["own:field_conditions:end"]),
      "weather": (2, ["own:weathers:try_start", "own:weathers:end", "own:weathers:start"]),
      "switch": (4, ["switch_out", "switch_in"]),
      "lock": (0, []),
      "unlock": (0, []),
      "use_move": (0, []),
      "set_target": (0, []),
      "credit": (0, []),
      "consume_item": (1, []),
      "set_item": (1, []),
      "set_passive": (1, []),
      "set_types": (1, []),
      "modify": (0, []),
      "immune": (1, ["update"]),
      "block": (1, []),
      "text": (1, []),
      "say": (1, []),
      "announce": (1, []),
      "cue": (1, []),
      "ask": (1, []),
      "restore": (1, ["update"]),
      "raise": (1, []),
      "reset_stages": (0, []),
      "delay": (0, []),
      "reward": (0, []),
      "end_battle": (1, []),
      "teach": (1, []),
      "delay_hit": (0, []),
      "absorb": (0, []),
      "recruit": (20, ["recruited"]),
      "keep_item": (0, []),
      "form": (2, []),
      "transform": (6, []),
      "train": (1, []),
      "encounter_rate": (0, []),
      "encounter_levels": (0, []),
      "encounter_level_bias": (0, []),
      "encounter_skip_below": (0, []),
      "encounter_type": (0, []),
      "encounter_field": (0, []),
      "encounter_reroll": (0, []),
      "field_effect": (0, []),
      "inherit": (0, []),
      "inherit_pick": (0, []),
      "inherit_odds": (0, []),
      "inherit_add": (0, []),
   ]

   /// Statements that hand something on from an input to a combination's result, in the order of their numbers.
   static let INHERIT = ["inherit", "inherit_pick", "inherit_odds", "inherit_add"]

   /// Statements that change a roll for an encounter, in the order of their numbers.
   static let ENCOUNTER = ["encounter_rate", "encounter_levels", "encounter_level_bias", "encounter_skip_below",
                           "encounter_type", "encounter_field", "encounter_reroll"]
}
