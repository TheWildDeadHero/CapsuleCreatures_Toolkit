/// A ruleset rule was broken; the message says where and how.
public struct RulesetError: MessageError
{
   public let message: String

   public init(_ message: String)
   {
      self.message = message
   }
}

/// An inclusive range of whole numbers.
public struct ValueRange: Hashable
{
   public let lo: Int
   public let hi: Int

   public init(_ lo: Int, _ hi: Int)
   {
      self.lo = lo
      self.hi = hi
   }

   /// A value moved inside the range.
   public func clamp(_ value: Int) -> Int { max(lo, min(hi, value)) }

   /// Whether another range lies inside this one.
   public func holds(_ other: ValueRange) -> Bool { other.lo >= lo && other.hi <= hi }

   /// The smallest range with both.
   public func joined(_ other: ValueRange) -> ValueRange { ValueRange(min(lo, other.lo), max(hi, other.hi)) }

   /// The range as messages show it.
   public var words: String { "[\(lo), \(hi)]" }

   /// The range as a manifest writes it.
   public var json: Json { [.int(lo), .int(hi)] }
}

/// The words and limits of the ruleset language (the engine's tools/ruleset_compiler.py).
public enum RulesetLanguage
{
   /// Schema of a ruleset manifest.
   public static let SCHEMA = "capsule.ruleset/2"

   /// The formulas the engine calls, with their inputs in call order.
   public static let FORMULA_SLOTS: OrderedMap<String, [String]> = OrderedMap([
      ("exp_gain", ["yield", "level", "victor_level", "participants", "foe_rank", "outsider"]),
      ("reward", ["reward_base", "level"]),
      ("escape_odds", ["speed", "foe_speed", "attempts"]),
   ])

   /// Formula slots that are gone, with what replaced them.
   static let RETIRED_SLOTS = [
      ("pp_max", "the pp_max slot is gone: a move resource's \"max\" names a formula of (base, raises); declare " +
                 "it as a named formula, e.g. \"pp_max\": {\"args\": [\"pp_base\", \"pp_ups\"], \"expr\": ..., " +
                 "\"range\": ...} (tools/battle_resources.py migrates a battle)"),
   ]

   /// Inputs of every stat formula, in call order.
   public static let STAT_INPUTS = ["base", "gene", "training", "awaken", "level", "trait_pct"]

   /// Inputs a growth expression may use.
   public static let GROWTH_INPUTS = ["n"]

   /// What every intermediate result must stay inside.
   public static let INT32 = ValueRange(Int(Int32.min), Int(Int32.max))

   /// Largest shift of << and >>.
   public static let SHIFT_MAX = 31

   static let BIT_OPS: Set = ["&", "|", "^"]
   static let SHIFT_OPS: Set = ["<<", ">>"]

   /// Binary operators by precedence, lowest first.
   public static let LEVELS = [["||"], ["&&"], ["==", "!="], ["<", "<=", ">", ">="], ["|"], ["^"], ["&"],
                               ["<<", ">>"], ["+", "-"], ["*", "/", "%"]]

   /// The unary operators.
   public static let UNARY_OPERATORS = ["-", "!", "~"]

   /// Functions and their argument counts.
   public static let FUNCTIONS: OrderedMap<String, Int> = OrderedMap([
      ("min", 2), ("max", 2), ("clamp", 3), ("abs", 1), ("isqrt", 1), ("isqrt_ceil", 1), ("if", 3),
   ])

   /// Pipeline helpers and their argument counts.
   public static let HELPERS: OrderedMap<String, Int> = OrderedMap([
      ("staged", 2), ("accuracy_staged", 2), ("stage_scale", 3), ("crit_chance", 1), ("crit_out_of", 1),
      ("mulq8", 2), ("pow2", 2), ("type_scale", 1),
   ])

   /// Constants the battle rules give pipelines.
   public static let BATTLE_CONSTANTS = ["STAT_CAP", "LEVEL_MAX"]

   /// Numbers in a range.
   static let RANGE_LENGTH = 2

   /// First level a growth table computes; level 1 starts with no experience.
   static let FIRST_GROWN_LEVEL = 2

   // -- engine facts -------------------------------------------------------------------------------------------------

   /// A stage's range lies within plus and minus this.
   public static let STAGE_LIMIT = 15

   /// The stage id of a stat without a stage.
   public static let NO_STAGE = 0xFF

   /// Types per battler.
   public static let MAX_TYPES_PER = 3

   /// The factor of x1 in 8-bit fixed point.
   public static let Q8_ONE = 256

   /// Bits such a factor is scaled by.
   static let Q8_SHIFT = 8

   /// How a type chart combines the tiers of several types.
   public static let COMBINE_MODES = ["exponent", "multiply", "sequential"]

   /// Inputs a run may leave out, with the value the engine passes for "none".
   public static let INPUT_DEFAULTS = ["offense_stage_id": NO_STAGE, "defense_stage_id": NO_STAGE,
                                       "speed_stage_id": NO_STAGE, "rate_bonus": 0]

   /// Most doublings and halvings of pow2().
   static let POW2_MAX_UP = 8
   static let POW2_MAX_DOWN = 16

   static let U16_MAX = 0xFFFF
   static let BYTE_MAX = 0xFF
   static let PERCENT_MAX = 100

   /// Bits of a random draw, and the values a roll may span.
   public static let DRAW_BITS = 16
   public static let DRAW_SPAN = 1 << DRAW_BITS

   static let BOOL_RANGE = ValueRange(0, 1)
   static let INT16_RANGE = ValueRange(Int(Int16.min), Int(Int16.max))

   /// Range a point handler sees its value in.
   public static let POINT_VALUE_RANGE = ValueRange(0, U16_MAX)

   /// Most points, and most sources of one.
   public static let MAX_POINTS = 16
   public static let MAX_POINT_SOURCES = 8

   /// Where a point's handlers may come from, in the engine's order.
   public static let POINT_SOURCES = ["user.passive", "user.item", "user.status", "target.passive", "target.item",
                                      "target.status", "weather", "move", "user.side", "target.side",
                                      "user.volatile", "target.volatile"]

   /// Sources a point may name without a battler; they mean the holder's.
   public static let HOLDER_SOURCES = ["passive", "item", "status", "side", "volatile"]

   /// The point the engine runs on a move's type.
   public static let MOVE_TYPE_POINT = "move_type"

   /// Whom a point may belong to.
   public static let HOLDERS = ["user", "target", "self"]

   /// Highest value and fee of a combination.
   public static let COMBINE_VALUE_MAX = (1 << 24) - 1

   public static let MAX_COMBINE_METHODS = 16
   public static let MAX_COMBINE_COUNT = 8
   static let PAIR_COUNT = 2
   public static let MAX_NURSERY_SLOTS = 8

   /// Highest scale of an encounter rate (x16), and highest encounter method number.
   static let MAX_RATE_SCALE = 4096
   static let MAX_ENCOUNTER_METHOD = 15

   /// Whether a name is a formula's, point's or variable's: lower case, digits and underscores, a letter first.
   public static func is_formula_name(_ name: String) -> Bool
   {
      return matches(name, first: { $0.is_lower }, rest: { $0.is_lower || $0.is_digit })
   }

   /// Whether a name is a constant's: capitals, digits and underscores, a letter first.
   public static func is_constant_name(_ name: String) -> Bool
   {
      return matches(name, first: { $0.is_upper }, rest: { $0.is_upper || $0.is_digit })
   }

   /// Whether a name is an identifier.
   public static func is_input_name(_ name: String) -> Bool
   {
      let is_letter = { (byte: UInt8) in byte.is_lower || byte.is_upper }
      return matches(name, first: { is_letter($0) || $0.is_underscore }, rest: { is_letter($0) || $0.is_digit })
   }

   private static func matches(_ name: String, first: (UInt8) -> Bool, rest: (UInt8) -> Bool) -> Bool
   {
      guard let start = name.utf8.first, first(start) else
      {
         return false
      }

      return name.utf8.dropFirst().allSatisfy { rest($0) || $0.is_underscore }
   }
}

extension UInt8
{
   /// Whether it is an ASCII lower-case letter.
   var is_lower: Bool { (UInt8(ascii: "a")...UInt8(ascii: "z")).contains(self) }

   /// Whether it is an ASCII capital.
   var is_upper: Bool { (UInt8(ascii: "A")...UInt8(ascii: "Z")).contains(self) }

   /// Whether it is an ASCII digit.
   var is_digit: Bool { (UInt8(ascii: "0")...UInt8(ascii: "9")).contains(self) }

   /// Whether it is an underscore.
   var is_underscore: Bool { self == UInt8(ascii: "_") }
}
