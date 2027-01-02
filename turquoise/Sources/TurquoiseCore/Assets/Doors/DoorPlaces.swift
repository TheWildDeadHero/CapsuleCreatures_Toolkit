/// Finds the cells of a world's maps a door is on.
enum DoorPlaces
{
   /// A cell with a door.
   struct Place: Equatable
   {
      let cell: Cell
      let door: String

      /// What puts the door there, in words.
      let reason: String
   }

   private static let WARPS = "warps"

   /// The doors of a map: those of its warps, then those of the metatiles it shows.
   /// - Parameter key: the door looked for; nil: any.
   static func on(_ world: World, _ map_name: String, _ key: String? = nil) throws -> [Place]
   {
      let warps = try world.map(map_name).data.child("events")?.array(WARPS)?.items ?? []

      let on_warps = warps.enumerated().compactMap { i, warp -> Place? in
         guard let door = warp.object?.text(DoorBinding.NAME_SPACE), key == nil || door == key,
               let at = warp.object?.array("at")?.integers, at.count > 1 else
         {
            return nil
         }

         return Place(cell: Cell(at[0], at[1]), door: door, reason: "warp \(i)")
      }

      let rules = DoorBindingEdits.bindings(world.file.data).compactMap(\.object).filter {
         key == nil || $0.text("door") == key
      }

      guard let map = world.compiled_map(map_name).value, !rules.isEmpty else
      {
         return on_warps
      }

      // The first rule that names a metatile counts.
      var doors: [Int: (door: String, name: String)] = [:]

      for (id, name) in map.dictionary.enumerated()
      {
         let parts = name.split(separator: "/", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)

         if let rule = rules.first(where: {
            $0.text("metatile") == parts.last && [DoorBinding.ANY_TILESET, parts[0]].contains($0.text("tileset"))
         })
         {
            doors[id] = (rule["door"].words, name)
         }
      }

      return on_warps + on_metatiles(map, doors, besides: Set(on_warps.map(\.cell)))
   }

   private static func on_metatiles(_ map: CompiledMap, _ doors: [Int: (door: String, name: String)],
                                    besides taken: Set<Cell>) -> [Place]
   {
      let size = MapFormat.CHUNK

      let found = doors.isEmpty ? [] : map.chunks.flatMap { chunk in
         chunk.cells.indices.compactMap { i -> Place? in
            let cell = Cell(chunk.at.x * size + i % size, chunk.at.y * size + i / size)

            guard chunk.cells[i] != CompiledMap.UNPAINTED, !taken.contains(cell),
                  let hit = chunk.layers.lazy.compactMap({ doors[$0[i]] }).first else
            {
               return nil
            }

            return Place(cell: cell, door: hit.door, reason: "metatile \(hit.name)")
         }
      }

      return found.sorted { ($0.cell.y, $0.cell.x) < ($1.cell.y, $1.cell.x) }
   }

   /// A place of a door to show it at, on the preferred map if it can be.
   static func first(_ world: World, _ key: String, on preferred: String?) throws -> (map: String, place: Place)?
   {
      let bindings = DoorBindingEdits.bindings(world.file.data).compactMap(\.object)
      let tilesets = Set(bindings.filter { $0.text("door") == key }.compactMap { $0.text("tileset") })

      let others = world.map_names.lazy.filter { name in
         name != preferred && (tilesets.contains(DoorBinding.ANY_TILESET) ||
                               !tilesets.isDisjoint(with: (try? world.map(name))?.data.texts("tilesets") ?? []))
      }

      if let preferred, world.map_names.contains(preferred), let place = try on(world, preferred, key).first
      {
         return (preferred, place)
      }

      for name in others
      {
         if let place = try on(world, name, key).first
         {
            return (name, place)
         }
      }

      return nil
   }
}
