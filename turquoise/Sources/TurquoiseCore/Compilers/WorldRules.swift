/// What a map's compile takes from its world.
public struct WorldRules
{
   private static let MAX_MAP_KINDS = 254
   private static let MAX_LIT_HALF = 255
   private static let MAX_BRIGHTNESS = 16

   private static let DARKNESS_LEVEL_KEYS: Set = ["lit", "brightness"]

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
      tags = try WorldRules.name_list(world, "map_tags", most: MapFormat.MAX_MAP_TAGS)
      darkest = try WorldRules.darkness_levels(world)
      kinds = try WorldRules.name_list(world, "map_kinds", most: WorldRules.MAX_MAP_KINDS)
   }

   private static func darkness_levels(_ world: JsonObject) throws -> Int
   {
      guard world.has("darkness_levels") else
      {
         return MapFormat.DEFAULT_DARKNESS_LEVELS
      }

      guard let levels = world.array("darkness_levels"), levels.count <= MapFormat.MAX_DARKNESS else
      {
         throw ManifestError("world: darkness_levels must be a list of at most \(MapFormat.MAX_DARKNESS) levels")
      }

      for (i, value) in levels.items.enumerated()
      {
         let at = "world darkness level \(i + 1)"
         let level = try Manifests.check_keys(Manifests.strip(value), DARKNESS_LEVEL_KEYS, at)
         try Manifests.integer(level["lit"], 0, MAX_LIT_HALF, "\(at) lit")
         try Manifests.integer(level["brightness"], 0, MAX_BRIGHTNESS, "\(at) brightness")
      }

      return levels.count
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
