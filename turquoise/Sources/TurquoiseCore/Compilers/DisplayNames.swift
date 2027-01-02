/// The names a player sees. Two of one kind may not show the same text, unless the world's advanced configuration
/// allows it: a repeat is mostly a mistake.
public enum DisplayNames
{
   /// World manifest key of the advanced configuration.
   public static let ADVANCED_KEY = "advanced"

   /// The setting that lets shown names repeat.
   public static let DUPLICATES_KEY = "duplicate_display_names"

   /// Every advanced setting with its default.
   private static let DEFAULTS = [DUPLICATES_KEY: false]

   /// The world's advanced configuration, checked, with defaults filled in.
   public static func advanced(_ world: JsonObject) throws -> [String: Bool]
   {
      var settings = DEFAULTS
      let listed = DEFAULTS.keys.sorted().joined(separator: ", ")

      guard !world[ADVANCED_KEY].is_null else
      {
         return settings
      }

      guard let given = world.child(ADVANCED_KEY) else
      {
         throw ManifestError("world \(ADVANCED_KEY): an object of settings (\(listed))")
      }

      let unknown = given.keys.filter { DEFAULTS[$0] == nil }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("world \(ADVANCED_KEY): unknown setting(s) \(unknown.joined(separator: ", ")) " +
                             "(the settings: \(listed))")
      }

      for (key, value) in given.entries
      {
         guard let flag = value.flag else
         {
            throw ManifestError("world \(ADVANCED_KEY) \(key): true or false")
         }

         settings[key] = flag
      }

      return settings
   }

   /// Whether the world lets shown names repeat; a malformed block reads as the default.
   public static func duplicates_allowed(_ world: JsonObject) -> Bool
   {
      return world.child(ADVANCED_KEY)?[DUPLICATES_KEY].flag == true
   }

   /// What is wrong with the first name two owners share, or nil.
   /// - Parameter owners: each owner as messages name it, with its shown name, in manifest order.
   public static func repeated(_ owners: [(owner: String, text: String)], _ world: JsonObject) -> String?
   {
      guard !duplicates_allowed(world) else
      {
         return nil
      }

      var first: [String: String] = [:]

      for (owner, text) in owners
      {
         if let other = first[text]
         {
            return "\(owner) shows the same name \(JsonText.repr(text)) as \(other) (shown names repeat only with " +
                   "the world's \"\(ADVANCED_KEY)\": {\"\(DUPLICATES_KEY)\": true})"
         }

         first[text] = owner
      }

      return nil
   }
}
