/// Where and how a battle takes place, as names the effect code may ask for (the engine's tools/battlec/context.py).
public struct BattleContext
{
   public static let CONTEXT_KEY = "battle_context"

   /// The section's lists.
   public static let LISTS = ["encounter_methods", "map_kinds", "battle_kinds", "times_of_day"]

   private static let TIMES_OF_DAY = "times_of_day"
   private static let MAX_METHODS = 16
   private static let MAX_OTHERS = 254

   /// The growth value whose names are the clock's periods.
   static let TIME_OF_DAY_CONTEXT = "time_of_day"

   /// The most names a list holds.
   public static func max_names(_ list: String) -> Int { list == LISTS[0] ? MAX_METHODS : MAX_OTHERS }

   public let encounter_methods: [String]
   public let map_kinds: [String]
   public let battle_kinds: [String]
   public let times_of_day: [String]

   /// The names of a list.
   public func names(_ list: String) -> [String]
   {
      return [encounter_methods, map_kinds, battle_kinds, times_of_day][BattleContext.LISTS.firstIndex(of: list)!]
   }

   private static func is_name(_ text: String) -> Bool
   {
      return text.utf8.first.map { $0.is_lower || $0.is_upper } ?? false &&
             text.utf8.allSatisfy { $0.is_lower || $0.is_upper || $0.is_digit || " _-".utf8.contains($0) }
   }

   private static func names(_ given: JsonObject, _ key: String, _ where_: String) throws -> [String]
   {
      let place = "\(where_).\(key)"

      guard let entries = given.get(key, missing: []).array, entries.count <= max_names(key) else
      {
         throw ManifestError("\(place): a list of at most \(max_names(key)) names")
      }

      for (index, value) in entries.items.enumerated()
      {
         guard let name = value.text, is_name(name) else
         {
            throw ManifestError("\(place)[\(index)]: a name (a letter first), got \(JsonText.repr(value))")
         }
      }

      guard Set(entries.texts).count == entries.count else
      {
         throw ManifestError("\(place): a name is given twice")
      }

      return entries.texts
   }

   /// Reads the section.
   /// - Parameter clock: the periods the growth values name, taken when the section has none.
   init(_ value: Json, clock: [String]?, _ where_: String) throws
   {
      let place = "\(where_): \(BattleContext.CONTEXT_KEY)"

      guard let given = value.is_null ? JsonObject() : value.object else
      {
         throw ManifestError("\(place): an object of name lists (\(BattleChecks.listed(BattleContext.LISTS)))")
      }

      try BattleChecks.keys(.object(given), Set(BattleContext.LISTS), place)
      let lists = try BattleContext.LISTS.map { try BattleContext.names(given, $0, place) }
      let own_clock = given.has(BattleContext.TIMES_OF_DAY)
      (encounter_methods, map_kinds, battle_kinds) = (lists[0], lists[1], lists[2])
      times_of_day = own_clock ? lists[3] : clock ?? []
   }
}
