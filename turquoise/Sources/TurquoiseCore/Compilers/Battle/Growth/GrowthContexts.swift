/// A value the game gives a creature's change besides its record: the time of day, the place... (parts of the engine's
/// tools/battlec/growth.py).
public struct GrowthContext
{
   public static let TIME_OF_DAY = BattleContext.TIME_OF_DAY_CONTEXT
   public static let CONTEXT_SOURCES = ["game", "clock"]
   public static let MAX_CONTEXT_VALUES = 8

   /// The range of the clock's value, and of a value without one.
   public static let CLOCK_RANGE = ValueRange(0, 0xFF)
   public static let DEFAULT_CONTEXT_RANGE = ValueRange(0, 0xFF)

   private static let LIMIT = (1 << 30) - 1
   private static let KEYS: Set = ["name", "values", "range", "default"]

   public let name: String

   /// The names of its values, from 0 on.
   public let values: [String]

   public let range: ValueRange
   public let `default`: Int
   public let source: Int

   /// Reads the values.
   static func contexts(_ value: Json, _ where_: String) throws -> [GrowthContext]
   {
      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= MAX_CONTEXT_VALUES else
      {
         throw ManifestError("\(where_): a list of at most \(MAX_CONTEXT_VALUES) context values")
      }

      var found: [GrowthContext] = []

      for (index, value) in entries.items.enumerated()
      {
         found.append(try GrowthContext(value, found.map(\.name), "\(where_)[\(index)]"))
      }

      return found
   }

   private init(_ value: Json, _ before: [String], _ where_: String) throws
   {
      let entry = try BattleChecks.keys(value, GrowthContext.KEYS, where_)

      guard let name = entry.text("name"), BattleChecks.is_lower_name(name) else
      {
         throw ManifestError("\(where_).name: a lower-case identifier")
      }

      guard !before.contains(name), name != WhenScope.TRIGGER_INPUT, name != WhenScope.ITEM_INPUT else
      {
         throw ManifestError("\(where_).name: \(JsonText.repr(name)) is taken")
      }

      let is_clock = name == GrowthContext.TIME_OF_DAY
      let (values, range) = try GrowthContext.values(entry, is_clock: is_clock, where_)

      guard !is_clock || GrowthContext.CLOCK_RANGE.holds(range) else
      {
         throw ManifestError("\(where_): the clock's time of day is 0 to \(GrowthContext.CLOCK_RANGE.hi)")
      }

      var missing = entry.get("default", missing: .int(range.lo))

      if let word = missing.text
      {
         guard let index = values.firstIndex(of: word) else
         {
            let known = values.isEmpty ? "its values (none named)" : BattleChecks.listed(values)
            throw ManifestError("\(where_).default: one of \(known)")
         }

         missing = .int(index)
      }

      self.name = name
      self.values = values
      self.range = range
      `default` = try BattleChecks.integer(missing, range.lo, range.hi, "\(where_).default")
      source = GrowthContext.CONTEXT_SOURCES.firstIndex(of: is_clock ? "clock" : "game")!
   }

   private static func values(_ entry: JsonObject, is_clock: Bool,
                              _ where_: String) throws -> ([String], ValueRange)
   {
      guard !entry.has("values") || !entry.has("range") else
      {
         throw ManifestError("\(where_): give values (names) or range, not both")
      }

      if entry.has("values")
      {
         guard let values = entry.array("values"), values.count > 0, values.texts.count == values.count,
               values.texts.allSatisfy(BattleChecks.is_lower_name) else
         {
            throw ManifestError("\(where_).values: a list of lower-case identifiers (value 0 first)")
         }

         guard Set(values.texts).count == values.count else
         {
            throw ManifestError("\(where_).values: a name is given twice")
         }

         return (values.texts, ValueRange(0, values.count - 1))
      }

      guard entry.has("range") else
      {
         return ([], is_clock ? CLOCK_RANGE : DEFAULT_CONTEXT_RANGE)
      }

      guard let ends = entry.array("range"), ends.count == BattleChecks.PAIR,
            ends.integers.count == BattleChecks.PAIR, ends.integers[0] <= ends.integers[1] else
      {
         throw ManifestError("\(where_).range: [lo, hi]")
      }

      let bounds = try ends.items.map { try BattleChecks.integer($0, -LIMIT, LIMIT, "\(where_).range") }
      return ([], ValueRange(bounds[0], bounds[1]))
   }
}
