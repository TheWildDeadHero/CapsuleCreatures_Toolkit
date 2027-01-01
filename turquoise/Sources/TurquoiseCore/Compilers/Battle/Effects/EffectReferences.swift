/// What effect code can read: a field of a battler, of the move, of the field or of a side, or a word on its own.
public struct EffectReference
{
   /// The engine's name of what is read; nil for a yes-or-no read by name and a record role.
   public let ref: String?

   /// The kind of its value: int, bool, battler, or a kind with names.
   public let kind: String

   /// What its argument names, or nil.
   public let arg: String?

   public let range: ValueRange
   public let is_writable: Bool

   /// The kind of thing a yes-or-no read asks for; "?" looks the name up.
   public let has: String?

   init(_ ref: String?, kind: String = "int", arg: String? = nil, range: ValueRange = EffectLanguage.WORD_RANGE,
        is_writable: Bool = false, has: String? = nil)
   {
      self.ref = ref
      self.kind = kind
      self.arg = arg
      self.range = range
      self.is_writable = is_writable
      self.has = has
   }
}

/// The references of the effect language (the engine's tools/effect_compiler.py).
public enum EffectReferences
{
   public typealias Table = OrderedMap<String, EffectReference>

   private static let BOOL = ValueRange(0, 1)
   private static let BYTE = EffectLanguage.BYTE_RANGE
   private static let INT8 = EffectLanguage.INT8
   private static let INT32 = EffectLanguage.INT32
   private static let POSITIVE = ValueRange(0, EffectLanguage.INT32.hi)
   private static let BATTLERS = ValueRange(0, EffectLanguage.MAX_BATTLERS - 1)
   private static let POSITIONS = ValueRange(0, EffectLanguage.MAX_POSITIONS - 1)
   private static let ACTIVE = ValueRange(0, EffectLanguage.MAX_POSITIONS)
   private static let SIDES = ValueRange(0, 3)
   private static let KINDS = ValueRange(0, 15)
   private static let INPUTS = ValueRange(0, EffectLanguage.MAX_COMBINE_INPUTS)

   static let STEP_EFFECT = "step_effect"
   static let COMBINE_METHOD = "combine_method"
   static let COMBINE_INPUTS = "combine_inputs"
   static let COMBINE_ITEM = "combine_item"
   static let TRANSFORMS_WITH = "transforms_with"

   /// What the engine can read, in the order of their numbers.
   static let REFS = ["hp", "max_hp", "level", "stat", "stage", "status", "status_counter", "status_aux", "counter",
                      "word", "type", "passive", "item", "species", "last_move", "taken_amount", "taken_from",
                      "taken_move", "taken_category", "taken_turn", "position", "side", "party", "species_field",
                      "alive", "can_switch", "move_type", "move_category", "move_power", "move_accuracy",
                      "move_priority", "move_base", "move_field", "weather_id", "weather_turns", "field_turns",
                      "side_turns", "side_layers", "side_active", "turn", "hits", "crit", "battler", "value", "dealt",
                      "move", "owner", "acted", "locked", "resource", "resource_max", "move_cost", "targeted_by",
                      "delayed_turns", "human", "unowned", "gene", "player_side", "absorbed", "field_effect_active",
                      "field_effect_remaining", "encounter_method", "map_kind", "battle_kind", "time_of_day", "caught",
                      "base_stat", "combine_item"]

   /// What a yes-or-no read can ask for, in the order of their numbers.
   static let HAS_KINDS = ["status", "volatile", "tag", "type", "move_flag", "side_cond", "field_cond"]

   /// Fields of a battler.
   public static let BATTLER: Table = OrderedMap([
      ("hp", .init("hp")), ("max_hp", .init("max_hp")), ("level", .init("level", range: BYTE)),
      ("stat", .init("stat", arg: "stats")), ("stage", .init("stage", arg: "stages", range: INT8)),
      ("status", .init("status", kind: "status", range: BYTE)),
      ("status_counter", .init("status_counter", range: BYTE, is_writable: true)),
      ("status_aux", .init("status_aux", range: BYTE, is_writable: true)),
      ("counter", .init("counter", arg: "counters", range: BYTE, is_writable: true)),
      ("word", .init("word", arg: "words", is_writable: true)),
      ("type", .init("type", kind: "type", arg: "index", range: BYTE)),
      ("passive", .init("passive", kind: "passive", range: BYTE)), ("item", .init("item", kind: "item")),
      ("species", .init("species", kind: "species")), ("last_move", .init("last_move", kind: "move")),
      ("taken.amount", .init("taken_amount")), ("taken.from", .init("taken_from", kind: "battler", range: BATTLERS)),
      ("taken.move", .init("taken_move", kind: "move")),
      ("taken.category", .init("taken_category", kind: "category", range: BYTE)), ("taken.turn", .init("taken_turn")),
      ("position", .init("position", range: POSITIONS)), ("side", .init("side", range: SIDES)),
      ("party", .init("party", range: POSITIONS)), ("species_field", .init("species_field", arg: "species_fields")),
      ("alive", .init("alive", kind: "bool", range: BOOL)),
      ("can_switch", .init("can_switch", kind: "bool", range: BOOL)),
      ("acted", .init("acted", kind: "bool", range: BOOL)), ("locked", .init("locked", kind: "bool", range: BOOL)),
      ("has", .init(nil, kind: "bool", arg: "has", range: BOOL, has: "?")),
      ("has_type", .init(nil, kind: "bool", arg: "types", range: BOOL, has: "type")),
      ("role", .init(nil, arg: "roles", range: POSITIVE)),
      ("resource", .init("resource", arg: "resources", is_writable: true)),
      ("resource_max", .init("resource_max", arg: "resources")), ("targeted_by", .init("targeted_by", kind: "move")),
      ("delayed_turns", .init("delayed_turns", range: BYTE)), ("human", .init("human", kind: "bool", range: BOOL)),
      ("unowned", .init("unowned", kind: "bool", range: BOOL)),
      ("player_side", .init("player_side", kind: "bool", range: BOOL)),
      ("gene", .init("gene", arg: "stats", range: BYTE)), ("caught", .init("caught", kind: "bool", range: BOOL)),
      ("base", .init("base_stat", arg: "stats")),
      ("transforms_with", .init(nil, kind: "bool", arg: "items", range: BOOL))
   ])

   /// Fields of the move.
   public static let MOVE: Table = OrderedMap([
      ("type", .init("move_type", kind: "type", range: BYTE)),
      ("category", .init("move_category", kind: "category", range: BYTE)), ("power", .init("move_power")),
      ("accuracy", .init("move_accuracy")), ("priority", .init("move_priority", range: INT8)),
      ("base", .init("move_base", arg: "resources", range: BYTE)), ("cost", .init("move_cost", arg: "resources")),
      ("field", .init("move_field", arg: "move_fields")),
      ("has", .init(nil, kind: "bool", arg: "move_flags", range: BOOL, has: "move_flag"))
   ])

   /// Fields of the whole field.
   public static let FIELD: Table = OrderedMap([
      ("weather", .init("weather_id", kind: "weather", range: BYTE)),
      ("weather_turns", .init("weather_turns", range: BYTE)),
      ("turns", .init("field_turns", arg: "field_conditions", range: BYTE)),
      ("has", .init(nil, kind: "bool", arg: "field_conditions", range: BOOL, has: "field_cond")),
      ("effect_active", .init("field_effect_active", kind: "bool", arg: "field_effects", range: BOOL)),
      ("effect_remaining", .init("field_effect_remaining", arg: "field_effects")),
      ("step_effect", .init("value", kind: "step_effect", range: KINDS)),
      ("combine_method", .init("value", kind: "combine_method", range: KINDS)),
      ("combine_inputs", .init("dealt", range: INPUTS)),
      ("combine_item", .init("combine_item", kind: "item", arg: "combine_items")),
      ("encounter_method", .init("encounter_method", kind: "encounter_method", range: BYTE)),
      ("map_kind", .init("map_kind", kind: "map_kind", range: BYTE)),
      ("battle_kind", .init("battle_kind", kind: "battle_kind", range: BYTE)),
      ("time_of_day", .init("time_of_day", kind: "time_of_day", range: BYTE))
   ])

   /// Fields of a side.
   public static let SIDE: Table = OrderedMap([
      ("turns", .init("side_turns", arg: "side_conditions", range: BYTE)),
      ("layers", .init("side_layers", arg: "side_conditions", range: BYTE)),
      ("active_count", .init("side_active", range: ACTIVE)),
      ("has", .init(nil, kind: "bool", arg: "side_conditions", range: BOOL, has: "side_cond"))
   ])

   /// Words that stand alone.
   public static let GLOBAL: Table = OrderedMap([
      ("turn", .init("turn")), ("hits", .init("hits", range: BYTE)),
      ("crit", .init("crit", kind: "bool", range: BOOL)), ("absorbed", .init("absorbed", kind: "bool", range: BOOL)),
      ("value", .init("value", range: INT32)), ("dealt", .init("dealt", range: POSITIVE)),
      ("move", .init("move", kind: "move")), ("owner", .init("owner"))
   ])

   /// The fields of what a reference starts with.
   static func table(_ head: String) -> Table
   {
      switch head
      {
         case "move":
            return MOVE

         case "field":
            return FIELD

         case "side":
            return SIDE

         default:
            return BATTLER
      }
   }

   /// A reference's number.
   static func number(_ ref: String) -> Int { REFS.firstIndex(of: ref)! }

   /// A yes-or-no kind's number.
   static func has_number(_ kind: String) -> Int { HAS_KINDS.firstIndex(of: kind)! }
}
