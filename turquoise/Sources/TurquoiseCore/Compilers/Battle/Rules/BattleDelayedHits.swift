/// Hits that land some turns after their move (the engine's tools/battlec/delayed.py).
public enum BattleDelayedHits
{
   /// What a landing may read as it was when the move was used.
   public static let AT_USE = ["stats", "stages", "level", "types", "target_defense"]
   public static let HIT_FLAGS = ["typed", "crit"]
   public static let DEFAULT_MISS_MESSAGE = "missed"
   public static let MAX_ACCURACY = BattleChecks.PERCENT
   public static let MAX_DELAYED_HITS = BattleChecks.NONE8
   private static let KEYS: Set = ["name", "at_use", "typed", "crit", "accuracy", "miss_message"]

   /// A delayed hit.
   public struct Hit
   {
      public let name: String
      public let at_use: Int
      public let flags: Int
      public let accuracy: Int
      public let missed: Int
      public let miss_message: String
   }

   /// Reads the section.
   static func hits(_ value: Json, _ messages: [String?], _ where_: String) throws -> [Hit]
   {
      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= MAX_DELAYED_HITS else
      {
         throw ManifestError("\(where_): delayed_hits must be a list of at most \(MAX_DELAYED_HITS) records")
      }

      var found: [Hit] = []

      for (index, value) in entries.items.enumerated()
      {
         found.append(try hit(value, found, messages, "\(where_): delayed_hits[\(index)]"))
      }

      return found
   }

   private static func hit(_ value: Json, _ before: [Hit], _ messages: [String?], _ where_: String) throws -> Hit
   {
      let entry = try BattleChecks.keys(value, KEYS, where_)

      guard let name = entry.text("name"), !name.isEmpty, !before.contains(where: { $0.name == name }) else
      {
         throw ManifestError("\(where_): needs a name of its own")
      }

      guard let at_use = entry.get("at_use", missing: .strings(AT_USE)).array, at_use.texts.count == at_use.count,
            at_use.texts.allSatisfy(AT_USE.contains), Set(at_use.texts).count == at_use.count else
      {
         throw ManifestError("\(where_).at_use: a list of \(BattleChecks.listed(AT_USE)) (each once)")
      }

      let flags = try HIT_FLAGS.enumerated().reduce(0) {
         $0 | (try BattleChecks.flag(entry, $1.element, true, where_) ? 1 << $1.offset : 0)
      }

      let accuracy = try BattleChecks.integer(entry.get("accuracy", missing: 0), 0, MAX_ACCURACY,
                                              "\(where_).accuracy")

      guard let miss = entry.get("miss_message", missing: .string(DEFAULT_MISS_MESSAGE)).text else
      {
         throw ManifestError("\(where_).miss_message: an engine message key")
      }

      guard let missed = messages.firstIndex(of: miss) else
      {
         throw ManifestError("\(where_).miss_message: \(JsonText.repr(miss)) is not one of the battle's messages")
      }

      return Hit(name: name, at_use: at_use.texts.reduce(0) { $0 | 1 << AT_USE.firstIndex(of: $1)! }, flags: flags,
                 accuracy: accuracy, missed: missed, miss_message: miss)
   }
}
