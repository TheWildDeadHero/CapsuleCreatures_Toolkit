/// The world's clock: the periods of a day, waiting, and the seasons.
public struct WorldClock: Equatable
{
   /// How seasons change, in the engine's order.
   public static let SEASON_MODES = ["fixed_days", "calendar_month"]

   private static let HOURS = 24
   private static let WEEKDAYS = 7
   private static let MAX_PERIODS = 8
   private static let MAX_SEASONS = 12
   private static let MAX_WAIT = HOURS * WEEKDAYS - 1
   private static let DEFAULT_START_HOUR = 10
   private static let DEFAULT_COOLDOWN = "30m"
   private static let DEFAULT_WAIT = 23
   private static let DEFAULT_SEASON_DAYS = 7
   private static let MAX_SEASON_DAYS = 0xFFFF
   private static let MAX_COOLDOWN = 0xFFFFFFFF
   private static let UNITS: [Character: Int] = ["s": 1, "m": 60, "h": 3600, "d": 86400]

   private static let KEYS: Set = ["periods", "start", "wait", "seasons"]
   private static let START_KEYS: Set = ["hour", "weekday"]
   private static let WAIT_KEYS: Set = ["cooldown", "max_hours_per_use"]
   private static let SEASON_KEYS: Set = ["names", "mode", "length_days"]

   /// The hours the day's periods start at.
   public let periods: [Int]

   /// The clock's first hour and weekday where no real clock is there.
   public let start_hour: Int
   public let start_weekday: Int

   /// Seconds between two uses of waiting.
   public let cooldown: Int

   /// Most hours one use waits.
   public let max_wait: Int

   /// The seasons' names.
   public let seasons: [String]

   /// The place of how they change in `SEASON_MODES`.
   public let mode: Int

   /// Days a season lasts.
   public let length_days: Int

   /// The world's clock, or nil without one.
   public init?(_ world: JsonObject) throws
   {
      guard world.has("clock") else
      {
         return nil
      }

      let where_ = "world clock"

      guard world.child("clock") != nil else
      {
         throw ManifestError("\(where_): an object")
      }

      let clock = try Manifests.check_keys(world["clock"], WorldClock.KEYS, where_)

      let part = { (key: String, keys: Set<String>) throws -> JsonObject in
         try Manifests.check_keys(clock.get(key, missing: .object(JsonObject())), keys, "\(where_) \(key)")
      }

      let given = clock.get("periods", missing: [0]).array
      let hours = given?.integers ?? []

      guard let given, hours.count == given.count, (1...WorldClock.MAX_PERIODS).contains(hours.count),
            hours.allSatisfy((0..<WorldClock.HOURS).contains), hours == Set(hours).sorted() else
      {
         throw ManifestError("\(where_): periods are 1-\(WorldClock.MAX_PERIODS) start hours " +
                             "(0-\(WorldClock.HOURS - 1)), ascending, each once")
      }

      periods = hours
      let start = try part("start", WorldClock.START_KEYS)
      start_hour = try Manifests.integer(start.get("hour", missing: .int(WorldClock.DEFAULT_START_HOUR)), 0,
                                         WorldClock.HOURS - 1, "\(where_) start hour")
      start_weekday = try Manifests.integer(start.get("weekday", missing: 0), 0, WorldClock.WEEKDAYS - 1,
                                            "\(where_) start weekday")
      let wait = try part("wait", WorldClock.WAIT_KEYS)
      cooldown = try WorldClock.seconds(wait.get("cooldown", missing: .string(WorldClock.DEFAULT_COOLDOWN)),
                                        "\(where_) wait cooldown")
      max_wait = try Manifests.integer(wait.get("max_hours_per_use", missing: .int(WorldClock.DEFAULT_WAIT)), 1,
                                       WorldClock.MAX_WAIT, "\(where_) wait max_hours_per_use")
      let seasons = try part("seasons", WorldClock.SEASON_KEYS)
      let named = seasons.get("names", missing: ["season"]).array
      let names = (named?.texts ?? []).filter { !$0.isEmpty }.distinct()

      guard let named, names.count == named.count, (1...WorldClock.MAX_SEASONS).contains(names.count) else
      {
         throw ManifestError("\(where_): seasons names are 1-\(WorldClock.MAX_SEASONS) distinct names")
      }

      self.seasons = names
      let modes = WorldClock.SEASON_MODES

      guard let index = seasons.get("mode", missing: .string(modes[0])).text.flatMap(modes.firstIndex) else
      {
         throw ManifestError("\(where_): seasons mode must be one of \(modes.joined(separator: ", "))")
      }

      mode = index
      length_days = try Manifests.integer(seasons.get("length_days", missing: .int(WorldClock.DEFAULT_SEASON_DAYS)),
                                          1, WorldClock.MAX_SEASON_DAYS, "\(where_) seasons length_days")
   }

   /// A duration in seconds: a whole number, or one with a unit ("30m").
   public static func seconds(_ value: Json, _ where_: String) throws -> Int
   {
      var found = value.integer

      if let text = value.text, let unit = text.last.flatMap({ UNITS[$0] }), text.count > 1,
         text.dropLast().allSatisfy(\.isWholeNumber)
      {
         let product = (Int(text.dropLast()) ?? Int.max).multipliedReportingOverflow(by: unit)
         found = product.overflow ? Int.max : product.partialValue
      }

      guard let found else
      {
         throw ManifestError("\(where_): a duration is whole seconds or a number with s, m, h or d (\"30m\")")
      }

      guard (0...MAX_COOLDOWN).contains(found) else
      {
         throw ManifestError("\(where_): at most \(MAX_COOLDOWN) seconds")
      }

      return found
   }
}
