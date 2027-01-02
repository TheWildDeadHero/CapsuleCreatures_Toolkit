/// The words and limits of the effect language, which moves, passives, items and conditions are written in (the
/// engine's tools/effect_compiler.py).
public enum EffectLanguage
{
   /// Schema of a file's or an owner's tree.
   public static let SCHEMA = "capsule.effect-ast/1"

   // -- limits of the engine -----------------------------------------------------------------------------------------

   public static let EFFECT_STACK = 16
   public static let EFFECT_LOCALS = 8
   static let CALL_DEPTH = 4
   static let EFFECT_DEPTH = 4

   /// Most events of a hook's program, and of one step of a battle.
   public static let HOOK_EVENT_BUDGET = 32
   public static let EVENTS_PER_STEP = 128

   static let MAX_REPEAT = 16
   static let MAX_ACTION_ARGS = 3
   public static let MAX_BATTLERS = 24
   static let MAX_POSITIONS = 6
   static let MAX_PICK = 8
   static let MAX_COUNTERS = 8
   static let MAX_WORDS = 4
   public static let MAX_TAGS = 16
   static let MAX_COMBINE_INPUTS = 8
   static let MAX_ID8 = 0xFF
   static let MAX_ID16 = 0xFFFE
   static let MAX_PROGRAM_BYTES = 0xFFFF
   static let MAX_EVENTS_FIELD = 0xFF
   static let NO_TEXT = 0xFFFF
   static let MAX_SHIFT = 31

   // -- ranges -------------------------------------------------------------------------------------------------------

   static let INT32 = RulesetLanguage.INT32
   static let INT16 = ValueRange(Int(Int16.min), Int(Int16.max))
   static let INT8 = ValueRange(Int(Int8.min), Int(Int8.max))
   static let BYTE_RANGE = ValueRange(0, 0xFF)
   static let WORD_RANGE = ValueRange(0, 0xFFFF)
   static let BOOL_RANGE = ValueRange(0, 1)

   /// x1 in 8-bit fixed point, and its bits.
   static let Q8_ONE = 256
   static let Q8_SHIFT = 8

   // -- owners -------------------------------------------------------------------------------------------------------

   /// The kinds of owner, with the structure's list that names them. The game's own rules have none.
   public static let OWNER_KINDS: OrderedMap<String, String?> = OrderedMap([
      ("move", "moves"), ("passive", "passives"), ("item", "items"), ("status", "statuses"),
      ("volatile", "volatiles"), ("weather", "weathers"), ("side_condition", "side_conditions"),
      ("field_condition", "field_conditions"), (GLOBAL_KIND, nil),
   ])

   public static let GLOBAL_KIND = "global"

   /// Kinds that start, end and may wait.
   public static let CONDITION_KINDS: Set = ["status", "volatile", "weather", "side_condition", "field_condition"]

   /// Kinds whose hooks run for a battler.
   static let BATTLER_KINDS = CONDITION_KINDS.union(["passive", "item", GLOBAL_KIND])

   /// Kinds a battler has only one of at a time.
   static let SINGLE_KINDS: Set = ["passive", "item", "status", "weather"]

   // -- words --------------------------------------------------------------------------------------------------------

   /// The words for a battler, in the order of their numbers.
   public static let BATTLER_SUBJECTS = ["holder", "other", "user", "target"]

   /// The word for a combination's inputs: input.0 or input.ROLE.
   static let INPUT_SUBJECT = "input"

   public static let BATTLER_SETS = ["foes", "adjacent_foes", "allies", "others", "all"]
   public static let MODIFY_MODES = ["by", "add", "set"]
   public static let SWITCH_MODES = ["pass", "ask", "random"]
   public static let ASK_KINDS = ["switch_target", "learn_move", "choice"]

   /// Kinds whose names are values, with the structure's list of the names.
   public static let VALUE_KINDS: OrderedMap<String, String> = OrderedMap([
      ("type", "types"), ("category", "categories"), ("status", "statuses"), ("weather", "weathers"),
      ("move", "moves"), ("item", "items"), ("passive", "passives"), ("species", "species"),
      ("step_effect", "step_effects"), ("combine_method", "combine_methods"),
      ("encounter_method", "encounter_methods"), ("map_kind", "map_kinds"), ("battle_kind", "battle_kinds"),
      ("time_of_day", "times_of_day"),
   ])

   /// The word for nothing of a kind, and its value for each kind.
   public static let NONE_WORD = "none"
   static let NONE_VALUES: OrderedMap<String, Int> = OrderedMap([
      ("move", WORD_RANGE.hi), ("item", WORD_RANGE.hi), ("species", WORD_RANGE.hi), ("type", BYTE_RANGE.hi),
      ("category", BYTE_RANGE.hi), ("status", BYTE_RANGE.hi), ("weather", BYTE_RANGE.hi), ("passive", BYTE_RANGE.hi),
      ("encounter_method", BYTE_RANGE.hi), ("map_kind", BYTE_RANGE.hi), ("battle_kind", BYTE_RANGE.hi),
   ])

   /// The lists holder.has(NAME) looks a name up in, in order.
   public static let HAS_LOOKUP = [(kind: "volatile", list: "volatiles"), (kind: "tag", list: "tags"),
                                   (kind: "status", list: "statuses")]

   /// Functions with their fewest and most arguments.
   public static let FUNCTIONS: OrderedMap<String, ClosedRange<Int>> = OrderedMap([
      ("min", 2...2), ("max", 2...2), ("clamp", 3...3), ("abs", 1...1), ("pick", 2...(MAX_PICK + 1)),
      ("scale", 2...2), ("chance", 2...2), ("between", 2...2), ("rand", 1...1), ("is_foe", 2...2),
      ("is_ally", 2...2), ("odds", 2...4),
   ])

   /// Functions that draw a random number.
   static let RANDOM_FUNCTIONS: Set = ["chance", "between", "rand", "odds"]

   /// The battlers odds() is between when none are named, and where they are among its arguments.
   public static let ODDS_DEFAULT_SUBJECTS = ["user", "target"]
   public static let ODDS_FIRST_BATTLER = 2

   /// Words that read what the code runs on; no local may have their names.
   public static let CONTEXT_WORDS = Set(BATTLER_SUBJECTS + EffectReferences.GLOBAL.keys + ["field", "side"])

   /// Words of statements; no local may have their names.
   public static let STATEMENT_WORDS: Set = ["let", "if", "else", "chance", "repeat", "max", "for", "in", "call",
                                             "yield", "stop", "fail", "return", "ask", "into", "on", "point", "sub",
                                             "tags", "when", "and", "or", "not"]

   public static let COMPARISONS: Set = ["==", "!=", "<", "<=", ">", ">="]

   /// The indent of a source.
   public static let INDENT = "   "

   // -- arithmetic ---------------------------------------------------------------------------------------------------

   /// A number moved into 32 bits.
   static func saturated(_ value: Int) -> Int { INT32.clamp(value) }

   /// A product that stops at the largest numbers of this computer.
   static func product(_ a: Int, _ b: Int) -> Int
   {
      let made = a.multipliedReportingOverflow(by: b)
      return made.overflow ? ((a < 0) == (b < 0) ? Int.max : Int.min) : made.partialValue
   }

   /// A decimal number in 8-bit fixed point, a half rounded up.
   static func decimal_q8(_ text: String) -> Int
   {
      let parts = text.split(separator: ".", omittingEmptySubsequences: false)
      let whole = Int(parts[0]) ?? INT32.hi
      var digits = parts[1].utf8.map { Int($0 - UInt8(ascii: "0")) }
      var share = 0

      // Doubling the digits after the point carries out one binary digit at a time; one more is for rounding.
      for _ in 0...Q8_SHIFT
      {
         var carry = 0

         for index in digits.indices.reversed()
         {
            let doubled = digits[index] * 2 + carry
            digits[index] = doubled % DECIMAL
            carry = doubled / DECIMAL
         }

         share = share * 2 + carry
      }

      return min(whole, INT32.hi) * Q8_ONE + (share + 1) / 2
   }

   private static let DECIMAL = 10
}
