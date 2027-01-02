/// Gives a tileset's metatile names in order (none for a tileset the world does not have).
public typealias MetatileNames = (_ tileset: String) -> [String]

extension Sequence where Element: Hashable
{
   /// The elements without repeats, in the order of their first appearance.
   public func distinct() -> [Element]
   {
      var seen: Set<Element> = []
      return filter { seen.insert($0).inserted }
   }
}

/// A map's metatile dictionary (the "tileset/metatile" names its cells index), the tilesets it draws from and its
/// behavior dictionary. A dictionary lists the metatiles painted, or is "all": every metatile of the map's tilesets.
public enum MapDictionary
{
   /// Parts the tileset from the metatile in a name.
   private static let SEPARATOR: Character = "/"

   /// The tileset of a "tileset/metatile" name.
   public static func tileset(of name: String) -> String { String(name.prefix { $0 != SEPARATOR }) }

   /// Whether a map's dictionary is every metatile of its tilesets.
   public static func uses_all(_ map: JsonObject) -> Bool { map.text("metatiles") == MapFormat.ALL_METATILES }

   /// The tilesets a map draws from: its list, or without one the tilesets its dictionary uses, in the world's order.
   public static func tilesets(_ map: JsonObject, world_tilesets: [String]? = nil) -> [String]
   {
      if let listed = map.array("tilesets")
      {
         return listed.texts
      }

      let used = map.texts("metatiles").map(tileset).filter { !$0.isEmpty }.distinct()

      guard let world_tilesets else
      {
         return used
      }

      return world_tilesets.filter(used.contains) + used.filter { !world_tilesets.contains($0) }
   }

   /// A map's dictionary, resolved.
   public static func names(_ map: JsonObject, _ metatiles: MetatileNames) -> [String]
   {
      return uses_all(map) ? every_metatile(tilesets(map), metatiles) : map.texts("metatiles")
   }

   /// The dictionary index of a metatile, added when missing. A map that lists its tilesets takes only theirs.
   public static func index(of name: String, in map: JsonObject, _ metatiles: MetatileNames) throws -> Int
   {
      if let listed = map.array("tilesets")?.texts, !listed.contains(tileset(of: name))
      {
         let offered = listed.isEmpty ? "none" : listed.joined(separator: ", ")
         throw DocumentError("\(JsonText.repr(name)) is not from one of this map's tilesets (\(offered))")
      }

      if uses_all(map)
      {
         guard let found = names(map, metatiles).firstIndex(of: name) else
         {
            throw DocumentError("\(JsonText.repr(name)) is not a metatile of this map's tilesets")
         }

         return found
      }

      let dictionary = map.array_or_new("metatiles")

      if let found = dictionary.items.firstIndex(of: .string(name))
      {
         return found
      }

      guard dictionary.count < MapFormat.MAX_METATILES else
      {
         throw DocumentError("the map's metatile dictionary is full (\(MapFormat.MAX_METATILES) entries)")
      }

      dictionary.append(.string(name))
      return dictionary.count - 1
   }

   /// Drops dictionary entries no layer or border uses, renumbering the cells.
   public static func compact(_ map: JsonObject) throws
   {
      guard !uses_all(map), let dictionary = map.array("metatiles") else
      {
         return
      }

      let used = Set(entry_rows(map).flatMap(\.integers))
      let keep = dictionary.items.indices.filter(used.contains)

      if keep.count == dictionary.count
      {
         return
      }

      let new_index = Dictionary(uniqueKeysWithValues: keep.enumerated().map { ($1, $0) })
      map["metatiles"] = .array(JsonArray(keep.map { dictionary[$0] }))

      try replace_entries(map) { old in
         guard let index = new_index[old] else
         {
            throw DocumentError("the map is damaged: a cell shows metatile \(old), past its dictionary")
         }

         return index
      }
   }

   /// Sets the tilesets a map draws from. Refused while metatiles of a tileset left out are still painted. An "all"
   /// dictionary is renumbered, so the map shows the same metatiles.
   public static func set_tilesets(_ map: JsonObject, _ new_tilesets: [String], world_tilesets: [String],
                                   _ metatiles: MetatileNames) throws
   {
      let chosen = new_tilesets.distinct()

      if let unknown = chosen.first(where: { !world_tilesets.contains($0) })
      {
         throw DocumentError("the world has no tileset \(JsonText.repr(unknown))")
      }

      if uses_all(map)
      {
         try renumber(map, from: names(map, metatiles), to: every_metatile(chosen, metatiles))
      }
      else
      {
         try compact(map)
         let painted = map.texts("metatiles").map(tileset).distinct().filter { !chosen.contains($0) }.sorted()

         if !painted.isEmpty
         {
            throw DocumentError("metatiles of \(painted.joined(separator: ", ")) are still painted on this map; " +
                                "erase them first")
         }
      }

      map["tilesets"] = .strings(chosen)
   }

   /// Makes a map's dictionary "all", or the list of metatiles painted; the map looks the same.
   public static func set_uses_all(_ map: JsonObject, _ all: Bool, _ metatiles: MetatileNames) throws
   {
      if all == uses_all(map)
      {
         return
      }

      if !all
      {
         map["metatiles"] = .strings(names(map, metatiles))
         try compact(map)
         return
      }

      if map.array("tilesets") == nil
      {
         throw DocumentError("an \"all\" dictionary needs the map's tilesets (choose them first)")
      }

      try renumber(map, from: map.texts("metatiles"), to: every_metatile(tilesets(map), metatiles))
      map["metatiles"] = .string(MapFormat.ALL_METATILES)
   }

   // -- behaviors ----------------------------------------------------------------------------------------------------

   /// A map's behavior dictionary; without one it is the world's first behavior.
   public static func behaviors(_ map: JsonObject, _ world_behaviors: [String]) -> [String]
   {
      if let listed = map.array("behaviors"), listed.count > 0
      {
         return listed.texts
      }

      return [world_behaviors.first ?? MapFormat.DEFAULT_BEHAVIOR]
   }

   /// The behavior name of a painted cell ("?" past the dictionary).
   public static func behavior_name(_ map: JsonObject, cell: Int, _ world_behaviors: [String]) -> String
   {
      let listed = behaviors(map, world_behaviors)
      let index = AttributeCell.get(cell, .behavior)
      return index < listed.count ? listed[index] : "?"
   }

   /// The behavior dictionary index of a world behavior, added when missing.
   public static func behavior_index(of name: String, in map: JsonObject, _ world_behaviors: [String]) throws -> Int
   {
      guard world_behaviors.contains(name) else
      {
         throw DocumentError("the world has no behavior \(JsonText.repr(name))")
      }

      var listed = behaviors(map, world_behaviors)

      if !listed.contains(name)
      {
         guard listed.count < MapFormat.MAX_BEHAVIORS else
         {
            throw DocumentError("the map's behavior dictionary is full (\(MapFormat.MAX_BEHAVIORS) entries)")
         }

         listed.append(name)
      }

      map["behaviors"] = .strings(listed)
      return listed.firstIndex(of: name)!
   }

   /// Drops behavior entries no cell uses, renumbering the cells. Entry 0 always stays: new cells have it.
   public static func compact_behaviors(_ map: JsonObject) throws
   {
      guard let listed = map.array("behaviors"), listed.count > 1 else
      {
         return
      }

      let rows = MapCells.chunks(map).flatMap { $0.array("cells")?.arrays ?? [] }
      let used = Set([0] + rows.flatMap { $0.integers.map { AttributeCell.get($0, .behavior) } })
      let keep = listed.items.indices.filter(used.contains)

      if keep.count == listed.count
      {
         return
      }

      map["behaviors"] = .array(JsonArray(keep.map { listed[$0] }))

      for row in rows
      {
         try replace(row) { cell in
            let position = keep.firstIndex(of: AttributeCell.get(cell, .behavior))
            return try AttributeCell.with(cell, .behavior, position ?? -1)
         }
      }
   }

   /// Renumbers the cells of a map that uses every metatile after the order of a tileset's metatiles has changed.
   /// - Parameters:
   ///   - before: The tileset's metatiles as they were.
   ///   - metatiles: Gives every tileset's metatiles as they are now.
   /// - Returns: whether the map's numbers follow that order at all.
   static func follow(_ map: JsonObject, _ tileset: String, before: [String], _ metatiles: MetatileNames) throws -> Bool
   {
      let uses = tilesets(map)

      guard uses_all(map), uses.contains(tileset) else
      {
         return false
      }

      try renumber(map, from: every_metatile(uses) { $0 == tileset ? before : metatiles($0) },
                   to: every_metatile(uses, metatiles))
      return true
   }

   /// Follows a metatile's new name in the map's own list.
   static func rename_metatile(_ map: JsonObject, _ old: String, to new: String)
   {
      if let listed = map.array("metatiles"), let index = listed.items.firstIndex(where: { $0.text == old })
      {
         listed[index] = .string(new)
      }
   }

   // -- helpers ------------------------------------------------------------------------------------------------------

   private static func every_metatile(_ tilesets: [String], _ metatiles: MetatileNames) -> [String]
   {
      return tilesets.flatMap { tileset in metatiles(tileset).map { "\(tileset)\(SEPARATOR)\($0)" } }
   }

   /// Renumbers a map's cells from one dictionary to another, by name.
   private static func renumber(_ map: JsonObject, from old: [String], to next: [String]) throws
   {
      guard next.count <= MapFormat.MAX_METATILES else
      {
         throw DocumentError("the map's tilesets offer \(next.count) metatiles; a dictionary holds " +
                             "\(MapFormat.MAX_METATILES)")
      }

      if old == next
      {
         return
      }

      let position = Dictionary(next.enumerated().map { ($1, $0) }, uniquingKeysWith: { _, last in last })

      try replace_entries(map) { entry in
         let name = old.indices.contains(entry) ? old[entry] : nil

         guard let name, let index = position[name] else
         {
            throw DocumentError("metatile \(name ?? String(entry)) is painted on this map but leaves its " +
                                "dictionary; erase it first")
         }

         return index
      }
   }

   private static func replace(_ row: JsonArray, _ change: (Int) throws -> Int) throws
   {
      for i in 0..<row.count
      {
         if let old = row[i].integer
         {
            row[i] = .int(try change(old))
         }
      }
   }

   private static func replace_entries(_ map: JsonObject, _ change: (Int) throws -> Int) throws
   {
      for row in entry_rows(map)
      {
         try replace(row, change)
      }
   }

   /// Every row of dictionary indices: the border's patterns, then the chunks' grids.
   private static func entry_rows(_ map: JsonObject) -> [JsonArray]
   {
      let border = map.child("border")?.array("layers")?.arrays ?? []
      let grids = MapCells.chunks(map).flatMap { $0.array("layers")?.arrays ?? [] }
      return border + grids.flatMap(\.arrays)
   }
}
