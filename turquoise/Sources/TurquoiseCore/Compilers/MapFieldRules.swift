/// What a map says about field actions: how dark it is, its tags and whether it is an escape point.
struct MapFieldRules
{
   /// The darkness level (0: lit).
   let darkness: Int

   /// A bit for each of the world's map tags.
   let tags: Int
   let is_escape_point: Bool

   /// Reads and checks a map's.
   /// - Parameters:
   ///   - tags: the world's map tags.
   ///   - darkest: the world's darkest level.
   ///   - place: what messages call the map.
   init(_ map: JsonObject, tags world_tags: [String], darkest: Int, _ place: String) throws
   {
      darkness = try Manifests.integer(map.get("darkness", missing: 0), 0, darkest, "\(place) darkness")

      let listed = map.get("tags", missing: []).array
      let positions = listed?.texts.distinct().compactMap(world_tags.firstIndex) ?? []

      guard let listed, positions.count == listed.count else
      {
         let offered = world_tags.isEmpty ? "none declared" : world_tags.joined(separator: ", ")
         throw ManifestError("\(place): tags lists the world's map_tags (\(offered)), each once")
      }

      tags = positions.reduce(0) { $0 | 1 << $1 }
      is_escape_point = try MapFieldRules.flag(map, "escape_point", missing: false, place)
   }

   /// A map's true or false.
   static func flag(_ map: JsonObject, _ key: String, missing: Bool, _ place: String) throws -> Bool
   {
      guard let flag = map.get(key, missing: .bool(missing)).flag else
      {
         throw ManifestError("\(place): \(key) must be true or false")
      }

      return flag
   }

   /// Refuses a map kind the world does not have.
   static func check_kind(_ map: JsonObject, _ kinds: [String], _ place: String) throws
   {
      let kind = map["kind"]

      if !kind.is_null && !kinds.contains(where: { $0 == kind.text })
      {
         let offered = kinds.isEmpty ? "none declared" : kinds.joined(separator: ", ")
         throw ManifestError("\(place): kind \(JsonText.repr(kind)) is not one of the world's map_kinds (\(offered))")
      }
   }
}
