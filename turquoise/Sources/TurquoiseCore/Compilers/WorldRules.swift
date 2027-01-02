/// What a map's compile takes from its world.
public struct WorldRules
{
   private static let MAX_MAP_KINDS = 254
   private static let MAX_OBJECT_KINDS = 254
   static let MAX_LIT_HALF = 255
   static let MAX_BRIGHTNESS = 16

   private static let DARKNESS_LEVEL_KEYS: Set = ["lit", "brightness"]

   /// What a level of darkness looks like.
   public struct DarknessLevel: Equatable
   {
      /// Half the size of the lit box around the walker, in pixels.
      public let lit: Int

      /// How dark the rest is (0 to 16).
      public let brightness: Int
   }

   /// The levels of a world that states none.
   static let DEFAULT_DARKNESS_LEVELS =
      [DarknessLevel(lit: 72, brightness: 6), DarknessLevel(lit: 56, brightness: 10),
       DarknessLevel(lit: 40, brightness: 13), DarknessLevel(lit: 24, brightness: 16)]

   /// The world's behavior names, in order.
   public let behaviors: [String]

   /// The world's map tags.
   public let tags: [String]

   /// The world's darkest level.
   public let darkest: Int

   /// The world's map kinds.
   public let kinds: [String]

   /// Reads the rules from a world manifest.
   public init(world: JsonObject) throws
   {
      let named = world.objects("behaviors").map { $0.text("name") ?? "?" }
      behaviors = named.isEmpty ? [MapFormat.DEFAULT_BEHAVIOR] : named
      tags = try WorldRules.map_tags(world)
      darkest = try WorldRules.darkness_levels(world).count
      kinds = try WorldRules.map_kinds(world)
   }

   /// The world's map kinds, checked.
   static func map_kinds(_ world: JsonObject) throws -> [String]
   {
      return try name_list(world, "map_kinds", most: MAX_MAP_KINDS)
   }

   /// The world's map tags, checked.
   static func map_tags(_ world: JsonObject) throws -> [String]
   {
      return try name_list(world, "map_tags", most: MapFormat.MAX_MAP_TAGS)
   }

   /// The world's object kinds, checked.
   static func object_kinds(_ world: JsonObject) throws -> [String]
   {
      return try name_list(world, "object_kinds", most: MAX_OBJECT_KINDS)
   }

   /// The world's vehicle classes' names, in class order; an entry without one gives an empty text.
   static func vehicle_names(_ world: JsonObject) -> [String]
   {
      let listed = world.get("vehicle_classes", missing: ["foot"]).array?.items ?? []
      return listed.map { ($0.object?["name"] ?? $0).text ?? "" }
   }

   /// The world's darkness levels, checked: level 1 is the first, a map's darkness goes up to the last.
   static func darkness_levels(_ world: JsonObject) throws -> [DarknessLevel]
   {
      guard world.has("darkness_levels") else
      {
         return DEFAULT_DARKNESS_LEVELS
      }

      guard let levels = world.array("darkness_levels"), levels.count <= MapFormat.MAX_DARKNESS else
      {
         throw ManifestError("world: darkness_levels must be a list of at most \(MapFormat.MAX_DARKNESS) levels")
      }

      return try levels.items.enumerated().map { i, value in
         let at = "world darkness level \(i + 1)"
         let level = try Manifests.check_keys(Manifests.strip(value), DARKNESS_LEVEL_KEYS, at)
         let lit = try Manifests.integer(level["lit"], 0, MAX_LIT_HALF, "\(at) lit")
         return DarknessLevel(lit: lit,
                              brightness: try Manifests.integer(level["brightness"], 0, MAX_BRIGHTNESS, "\(at) brightness"))
      }
   }

   /// The world's fade rules, checked.
   static func fade_rules(_ world: JsonObject) throws -> [FadeRule]
   {
      return try FadeRule.read(world.get("fade_rules", missing: []), kinds: map_kinds(world))
   }

   private static func name_list(_ world: JsonObject, _ key: String, most: Int) throws -> [String]
   {
      let listed = world.get(key, missing: []).array
      let names = (listed?.texts ?? []).filter { !$0.isEmpty }.distinct()

      guard let listed, listed.count <= most, names.count == listed.count else
      {
         throw ManifestError("world: \(key) must be a list of at most \(most) distinct names")
      }

      return names
   }
}
