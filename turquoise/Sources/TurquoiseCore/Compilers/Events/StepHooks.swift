/// Something the game does every so many steps.
public struct StepHook: Equatable
{
   private static let MAX_HOOKS = 32
   static let MAX_PERIOD = 32768
   private static let KEYS: Set = ["name", "period", "phase"]

   /// Its name.
   public let name: String

   /// Steps between two calls, a power of two.
   public let period: Int

   /// The step inside the period it is called on.
   public let phase: Int

   /// The world's step hooks; those without a phase are spread over the steps nobody uses.
   public static func read(_ value: Json) throws -> [StepHook]
   {
      guard !value.is_null else
      {
         return []
      }

      guard let listed = value.array, listed.count <= MAX_HOOKS else
      {
         throw ManifestError("world step_hooks: a list of up to \(MAX_HOOKS) hooks")
      }

      var names: Set<String> = []
      var taken: [Int: Set<Int>] = [:]

      let parsed = try listed.items.enumerated().map { i, value -> (name: String, period: Int, phase: Int?) in
         let place = "world step hook \(i)"
         let fields = try Manifests.check_keys(value, KEYS, place)

         guard let name = fields.text("name"), is_identifier(name), names.insert(name).inserted else
         {
            throw ManifestError("\(place): needs a unique identifier name")
         }

         let period = try Manifests.integer(fields["period"], 1, MAX_PERIOD, "\(place) period")

         guard period.nonzeroBitCount == 1 else
         {
            throw ManifestError("\(place): period \(period) is not a power of two (a counter of its own is game code)")
         }

         guard fields.has("phase") else
         {
            return (name, period, nil)
         }

         let phase = try Manifests.integer(fields["phase"], 0, period - 1, "\(place) phase")
         taken[period, default: []].insert(phase)
         return (name, period, phase)
      }

      return parsed.map { name, period, phase in
         let used = taken[period] ?? []
         let chosen = phase ?? (0..<period).first { !used.contains($0) } ?? 0
         taken[period, default: []].insert(chosen)
         return StepHook(name: name, period: period, phase: chosen)
      }
   }

   /// Whether a text is an identifier as Python sees it.
   static func is_identifier(_ text: String) -> Bool
   {
      guard let first = text.unicodeScalars.first else
      {
         return false
      }

      return (first == "_" || first.properties.isXIDStart) &&
             text.unicodeScalars.dropFirst().allSatisfy(\.properties.isXIDContinue)
   }
}

/// The names the engine's generated header gives maps and objects.
public enum IdNames
{
   /// A name as part of a C++ constant: capitals, with other characters as underscores.
   public static func constant(_ name: String) -> String
   {
      let shown = name.unicodeScalars.map { scalar -> Character in
         let is_plain = scalar.isASCII && scalar.properties.isAlphabetic || ("0"..."9").contains(scalar)
         return is_plain ? Character(scalar) : "_"
      }

      return shown.isEmpty ? "_" : String(shown).uppercased()
   }

   /// Refuses maps or objects whose constants would be the same.
   static func check(_ map_names: [String], objects: [String: [String]]) throws
   {
      var maps: [String: String] = [:]

      for name in map_names
      {
         let constant = constant(name)

         if let other = maps[constant]
         {
            throw ManifestError("maps \(JsonText.repr(other)) and \(JsonText.repr(name)) both become MAP_\(constant) " +
                                "in world_ids.h; rename one")
         }

         maps[constant] = name
      }

      var taken: [String: String] = [:]

      for map in map_names
      {
         for object in objects[map] ?? []
         {
            let constant = "OBJ_\(constant(map))_\(constant(object))"
            let shown = "map \(JsonText.repr(map)) object \(JsonText.repr(object))"

            if let other = taken[constant]
            {
               throw ManifestError("\(shown) and \(other) both become \(constant) in world_ids.h; rename one")
            }

            taken[constant] = shown
         }
      }
   }
}
