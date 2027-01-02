/// The locations imported maps name, with their banner styles and the conditions of their previews. Pictures and
/// sequences stay where they are; the world's own definitions win.
struct ImportedLocations
{
   private static let LOCATION = "location"
   private static let CONDITIONS = "encounter_conditions"

   private let world: World
   private let source: World

   init(_ task: WorldImport)
   {
      world = task.world
      source = task.source
   }

   /// A file of the other world, as this one names it.
   private func moved(_ file: String) -> String
   {
      return Files.relative(Files.real_path(source.resolve(file)),
                            to: Files.real_path(Files.folder(of: world.file.path)))
   }

   /// Adds the locations the new maps name.
   /// - Returns: what was done.
   func run(_ maps: OrderedMap<String, JsonObject>) throws -> [String]
   {
      let known = LocationEdits.locations(world.file.data)
      let theirs = LocationEdits.locations(source.file.data)
      var (wanted, homeless): ([String], [String]) = ([], [])

      for (name, map) in maps.entries where !map[ImportedLocations.LOCATION].is_null
      {
         let key = map[ImportedLocations.LOCATION].words

         if known.has(key)
         {
            continue
         }

         if theirs.child(key) == nil
         {
            homeless.append(name)
            map.remove(ImportedLocations.LOCATION)
         }
         else if !wanted.contains(key)
         {
            wanted.append(key)
         }
      }

      let lines = homeless.isEmpty ? [] : ["locations: maps \(homeless.joined(separator: ", ")) named a location the " +
                                           "source lacks; they are in none"]

      guard !wanted.isEmpty else
      {
         return lines
      }

      guard known.count + wanted.count <= LocationEdits.MAX_LOCATIONS else
      {
         throw DocumentError("the world would have more than \(LocationEdits.MAX_LOCATIONS) locations")
      }

      return lines + [try add(wanted, theirs)]
   }

   private func add(_ keys: [String], _ theirs: JsonObject) throws -> String
   {
      let data = world.file.data
      let (our_styles, their_styles) = (LocationEdits.styles(data), LocationEdits.styles(source.file.data))
      let known = (data.array(ImportedLocations.CONDITIONS)?.items ?? []).map { ($0.object?["name"] ?? $0).words }
      var (styles, conditions): ([String], [String]) = ([], [])
      let locations = keys.map { ($0, (theirs.child($0) ?? JsonObject()).copy()) }

      for (_, location) in locations
      {
         let banner = location["banner"].words

         if !location["banner"].is_null, !our_styles.has(banner), !styles.contains(banner)
         {
            if their_styles.child(banner) == nil
            {
               location.remove("banner")
            }
            else
            {
               styles.append(banner)
            }
         }

         for entry in location.child("preview")?.objects("sequences") ?? []
         {
            entry.text("sequence").map { entry["sequence"] = .string(moved($0)) }
            conditions += LocationEdits.conditions(entry["when"])
               .filter { !known.contains($0) && !conditions.contains($0) }.distinct()
         }
      }

      try world.file.edit("Import locations")
      {
         for name in styles
         {
            let style = (their_styles.child(name) ?? JsonObject()).copy()
            style.text("frame").map { style["frame"] = .string(moved($0)) }
            data.child_or_new(LocationEdits.STYLES)[name] = .object(style)
         }

         conditions.forEach { data.array_or_new(ImportedLocations.CONDITIONS).append(.string($0)) }
         locations.forEach { data.child_or_new(LocationEdits.LOCATIONS)[$0.0] = .object($0.1) }
      }

      let extras = [("banner styles", styles), ("encounter conditions", conditions)].filter { !$0.1.isEmpty }
      return "locations " + keys.joined(separator: ", ") +
         extras.map { " (\($0.0) \($0.1.joined(separator: ", ")))" }.joined()
   }
}
