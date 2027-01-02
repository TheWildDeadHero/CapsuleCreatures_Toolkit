/// The world a bestiary is about, as its compiler reads it.
struct BestiaryWorld
{
   /// The places a species appears in, by the species' key and the area.
   typealias Found = [UInt32: [Int: CompiledBestiary.HabitatRecord]]

   private static let SPECIES_SPACE = "species"

   /// What a world manifest may hold.
   private static let KEYS: Set =
      ["schema", "id", "vehicle_classes", "behaviors", "elevations", "elevation_priority", "tilesets", "maps", "start",
       "map_groups", "battle", "encounter_methods", "encounter_conditions", "encounter_tables", "scripts",
       "step_hooks", "transition", "banner_styles", "locations", "object_kinds", "map_tags", "flight_points",
       "darkness_levels", "draw_order", "doors", "interactions", "spotters", "clock", "plots", "map_kinds",
       "fade_rules", "worlds", "advanced"]

   let path: String
   let data: JsonObject
   let maps: [(name: String, path: String)]
   private let sources: ManifestSources

   var map_names: [String] { maps.map(\.name) }

   private var where_: String { "world \(Files.name(of: path))" }

   init(_ path: String, _ sources: ManifestSources) throws
   {
      self.path = path
      self.sources = sources
      let where_ = "world \(Files.name(of: path))"
      (data, maps) = try BestiaryWorld.naming(where_)
      {
         let given = try sources.load(path, "world")
         given.object?.remove(Manifests.EXTENSION_KEY)
         let data = try Manifests.check_keys(given, BestiaryWorld.KEYS, "world")
         let folder = Files.folder(of: path)
         return (data, (data.child("maps")?.entries ?? JsonObject().entries).map { ($0, Files.join(folder, $1.words)) })
      }
   }

   /// Names the world in front of what its own compilers refuse.
   private static func naming<Value>(_ where_: String, _ work: () throws -> Value) throws -> Value
   {
      do
      {
         return try work()
      }
      catch
      {
         throw ManifestError("\(where_): \(words(for: error))")
      }
   }

   /// The battle manifest the world names, or nil.
   var battle: String? { data.text("battle").map { Files.join(Files.folder(of: path), $0) } }

   static func species_key(_ name: String) throws -> UInt32
   {
      return try Manifests.asset_key(SPECIES_SPACE, name, "entry species")
   }

   // -- encounter tables ---------------------------------------------------------------------------------------------

   /// Where every species appears by the maps' encounter tables.
   struct Tables
   {
      var found: Found = [:]
      var methods: [String] = []
      var conditions: [String] = []

      /// The maps with tables that are in no area, in order.
      var unplaced: [String] = []
   }

   /// The maps' encounter tables, with what the levels of the worlds tree give the maps.
   private func encounters() throws -> EncounterCompiler.Encounters
   {
      var resolved = sources

      if let tree = try WorldTree(world: data, map_names: map_names)
      {
         for (name, map_path) in maps
         {
            guard let map = try sources.load(map_path, "map \(JsonText.repr(name))").object else
            {
               continue
            }

            resolved.documents[Files.full_path(map_path)] =
               .object(try tree.resolved_map(name, map, map_path: map_path, world_path: path))
         }
      }

      return try EncounterCompiler.compile(data, world_path: path, classes: WorldRules.vehicle_names(data), maps: maps,
                                           resolved)
   }

   func tables(_ areas: [CompiledBestiary.Area]) throws -> Tables
   {
      let encounters = try BestiaryWorld.naming(where_, encounters)
      var areas_of: [String: [Int]] = [:]

      for (i, area) in areas.enumerated()
      {
         area.maps.forEach { areas_of[$0, default: []].append(i) }
      }

      let keys = try encounters.species.map(BestiaryWorld.species_key)
      var shares: [Int: [Int: Fraction]] = [:]
      var result = Tables(methods: encounters.methods.map(\.name), conditions: encounters.conditions)
      var best: [UInt32: [Int: [Int: Fraction]]] = [:]
      var required: [UInt32: [Int: Int]] = [:]

      for name in map_names
      {
         guard let uses = encounters.uses[name], !uses.isEmpty else
         {
            continue
         }

         guard let areas = areas_of[name] else
         {
            result.unplaced.append(name)
            continue
         }

         for use in uses
         {
            let entries = encounters.tables[use.table].entries
            let table_shares = shares[use.table] ?? BestiaryWorld.shares(entries)
            shares[use.table] = table_shares

            for entry in entries
            {
               let (key, share) = (keys[entry.species], table_shares[entry.species] ?? Fraction(0, 1))

               for area in areas
               {
                  // What is required there is what every appearance requires.
                  required[key, default: [:]][area] = (required[key]?[area] ?? entry.requires) & entry.requires
                  let known = best[key]?[area]?[use.method] ?? share
                  best[key, default: [:]][area, default: [:]][use.method] = max(known, share)
               }
            }
         }
      }

      result.unplaced.sort()
      result.found = best.reduce(into: [:]) { found, item in
         let (key, areas) = item
         found[key] = Dictionary(uniqueKeysWithValues: areas.map { area, methods in
            let order = methods.keys.sorted()
            return (area, CompiledBestiary.HabitatRecord(area: area, methods: order.reduce(0) { $0 | 1 << $1 },
                                                         conditions: required[key]?[area] ?? 0,
                                                         shares: order.compactMap { methods[$0] }))
         })
      }
      return result
   }

   /// Each species' share of a table, from its weights without modifiers. Entries may need conditions, so a share is
   /// the best one over the sets of conditions the entries require, each taken as the only one that holds.
   private static func shares(_ entries: [EncounterCompiler.Entry]) -> [Int: Fraction]
   {
      var found: [Int: Fraction] = [:]

      for active in entries.map(\.requires).distinct()
      {
         let possible = entries.filter { $0.requires & ~active == 0 && $0.excludes & active == 0 }
         let total = possible.reduce(0) { $0 + $1.weight }

         for (species, weight) in Dictionary(possible.map { ($0.species, $0.weight) }, uniquingKeysWith: +)
         {
            let share = Fraction(weight, total)
            found[species] = max(found[species] ?? share, share)
         }
      }

      return found
   }

   // -- the worlds tree ----------------------------------------------------------------------------------------------

   /// Where the areas and the dexes sit in the worlds tree, or nil without one. Fills the dexes whose entries follow
   /// from the habitat.
   func places(_ compiled: inout CompiledBestiary) throws -> CompiledBestiary.Places?
   {
      let file = compiled.file

      guard let tree = try BestiaryWorld.naming(where_, { try WorldTree(world: data, map_names: map_names) }) else
      {
         if let scoped = compiled.dexes.first(where: { $0.scope != nil })
         {
            throw ManifestError("\(file): dex \(JsonText.repr(scoped.name)) has a scope, but the world has no worlds " +
                                "tree")
         }

         return nil
      }

      let areas = try compiled.areas.map { area -> CompiledBestiary.Place? in
         let level = try tree.place(area.maps, "\(file): area \(JsonText.repr(area.name))")
         return level.map { level in
            CompiledBestiary.Place(label: level.label,
                                   levels: Dictionary(uniqueKeysWithValues: level.chain.map { ($0.kind, $0.index) }))
         }
      }
      var levels: [Int?] = []

      for i in compiled.dexes.indices
      {
         let dex = compiled.dexes[i]

         guard let scope = dex.scope else
         {
            levels.append(nil)
            continue
         }

         let name = JsonText.repr(scope.name)

         guard let level = tree.levels[scope.kind]?.first(where: { $0.name == scope.name }) else
         {
            throw ManifestError("\(file): dex \(JsonText.repr(dex.name)) scope: no \(scope.kind.rawValue) \(name) in " +
                                "the world's worlds tree")
         }

         levels.append(level.index)

         if dex.is_from_habitat
         {
            guard let habitat = compiled.habitat else
            {
               throw ManifestError("\(file): dex \(JsonText.repr(dex.name)): entries " +
                                   "\"\(BestiaryFormat.HABITAT_ENTRIES)\" needs the habitat function")
            }

            let entries = habitat.records.indices.filter { entry in
               habitat.records[entry].contains { areas[$0.area]?.levels[scope.kind] == level.index }
            }

            guard !entries.isEmpty else
            {
               throw ManifestError("\(file): dex \(JsonText.repr(dex.name)): no entry's habitat lists an area under " +
                                   "\(scope.kind.rawValue) \(name)")
            }

            compiled.dexes[i].entries = entries.map { $0 + 1 }
         }
      }

      return CompiledBestiary.Places(areas: areas, dexes: levels, names: tree.levels.mapValues { $0.map(\.name) })
   }
}

extension WorldTree
{
   /// The nearest level that holds all of some maps; nil: none of them is in the tree.
   func place(_ maps: [String], _ where_: String) throws -> TreeLevel?
   {
      let chains = maps.compactMap { subregion_of[$0]?.chain }

      guard let first = chains.first else
      {
         return nil
      }

      if let shared = first.first(where: { level in chains.allSatisfy { $0.contains { $0 === level } } })
      {
         return shared
      }

      let worlds = chains.compactMap { $0.last?.name }.distinct().sorted().joined(separator: ", ")
      throw ManifestError("\(where_): its maps span the worlds \(worlds) (an area stays in one world)")
   }
}
