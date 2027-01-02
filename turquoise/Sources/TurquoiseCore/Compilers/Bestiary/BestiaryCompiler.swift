/// Compiles a game's bestiary: its entries' values, and what the engine computes for them from the world and the battle
/// data (the engine's tools/bestiary_compiler.py).
public struct BestiaryCompiler
{
   private let file: String
   private let world: BestiaryWorld?

   /// The battle manifest: the project's, else the one the world names.
   private let battle: String?
   private let sources: ManifestSources
   private var result: CompiledBestiary

   /// Compiles a bestiary.
   /// - Parameters:
   ///   - path: its manifest.
   ///   - world: the game's world, whose encounter tables give the habitat, or nil.
   ///   - battle: the game's battle manifest; nil: the world's.
   ///   - page: the game's code page.
   ///   - dex_entries: the project's own count of entries, which has to be the bestiary's, or nil.
   public static func compile(_ path: String, world: String?, battle: String?, page: CodePage, dex_entries: Int? = nil,
                              _ sources: ManifestSources) throws -> CompiledBestiary
   {
      let data = try BestiaryOutline.load(path, sources)
      let outline = BestiaryOutline(file: Files.name(of: path))
      let file = outline.file
      var result = CompiledBestiary(file: file)
      result.entries = try outline.entries(data["entries"])

      if let dex_entries, dex_entries != result.entries.count
      {
         throw ManifestError("\(file): the project's dex has \(dex_entries) entries but the bestiary has " +
                             "\(result.entries.count); leave \"dex\" out of project.json (the bestiary gives it) or " +
                             "make them agree")
      }

      let read_world = try world.map { try BestiaryWorld($0, sources) }
      result.areas = try outline.areas(data["areas"], world_maps: read_world?.map_names)
      result.dexes = try outline.dexes(data["dexes"], result.entries)
      result.functions = try outline.functions(data["functions"])
      result.parameters = try BestiaryParameter.read(data["parameters"], file)
      let clash = Set(result.functions.map(\.name)).intersection(result.parameters.map(\.name)).sorted()

      guard clash.isEmpty else
      {
         throw ManifestError("\(file): \(clash.joined(separator: ", ")) is both a parameter and a function")
      }

      var compiler = BestiaryCompiler(file: file, world: read_world, battle: battle ?? read_world?.battle,
                                      sources: sources, result: result)
      try compiler.fill(data, page)
      return compiler.result
   }

   private mutating func fill(_ data: JsonObject, _ page: CodePage) throws
   {
      let species = try battle.map { path in
         try naming("\(file)") { try Species(battle: path, sources) }
      }
      let values = BestiaryValues(file, species: species, areas: result.areas, page: page)
      result.species_names = species?.names ?? []
      result.species = try result.entries.map { entry in
         guard let name = entry.species else
         {
            return BestiaryFormat.NO_VALUE
         }

         return try values.species_number(.string(name), "\(file): entry \(JsonText.repr(entry.key)) species")
      }

      let overrides = try read_values(data, values)
      result.habitat = try habitat(overrides)
      result.reveal = try result.function(.reveal).map { try BestiaryReveal.compile($0, result) }
      result.held_items = try result.function(.held_items).map(held_items)
      result.research = try result.function(.research).map { function in
         let asks_moves = function.source.objects("tasks").contains { !$0["move"].is_null }
         return try BestiaryResearch.compile(function, result, moves: asks_moves ? try moves() : nil)
      }
      result.places = try world?.places(&result)
   }

   /// Puts a place in front of what another compiler refuses.
   private func naming<Value>(_ where_: String, _ work: () throws -> Value) throws -> Value
   {
      do
      {
         return try work()
      }
      catch let error as ManifestError
      {
         throw ManifestError("\(where_): \(error.message)")
      }
   }

   // -- values -------------------------------------------------------------------------------------------------------

   /// Fills in every entry's values.
   /// - Returns: the habitat's overrides, per entry.
   private mutating func read_values(_ data: JsonObject,
                                     _ values: BestiaryValues) throws -> [CompiledBestiary.Override?]
   {
      guard let given = data.get("values", missing: .object(JsonObject())).object else
      {
         throw ManifestError("\(file): values maps entry keys to their values")
      }

      let places = Dictionary(uniqueKeysWithValues: result.entries.enumerated().map { ($1.key, $0) })

      if let unknown = given.keys.first(where: { places[$0] == nil })
      {
         throw ManifestError("\(file): values: unknown entry \(JsonText.repr(unknown))")
      }

      result.values = try result.parameters.map { parameter in
         Array(repeating: try values.default_value(parameter), count: result.entries.count)
      }
      let parameters = Dictionary(uniqueKeysWithValues: result.parameters.enumerated().map { ($1.name, $0) })
      var overrides: [CompiledBestiary.Override?] = Array(repeating: nil, count: result.entries.count)

      for (key, value) in given.entries
      {
         let at = "\(file): entry \(JsonText.repr(key))"

         guard let own = value.object, let entry = places[key] else
         {
            throw ManifestError("\(at): values is an object of parameter values")
         }

         for (name, value) in own.entries
         {
            if let function = result.functions.first(where: { $0.name == name })
            {
               guard function.kind == .habitat else
               {
                  let shown = JsonText.repr(name)
                  throw ManifestError(function.kind == .held_items
                     ? "\(at): \(shown) is the held_items function: its items come from the battle manifest's " +
                       "species (unowned_items), an entry gives no value for it"
                     : "\(at): \(shown) is a function that takes no per-entry value")
               }

               overrides[entry] = try values.override(value, "\(at) \(name)")
               continue
            }

            guard let place = parameters[name] else
            {
               let known = result.parameters.map(\.name) + result.functions.map(\.name).sorted()
               throw ManifestError("\(at): unknown parameter \(JsonText.repr(name)) (" +
                                   "\(known.isEmpty ? "the manifest declares none" : known.joined(separator: ", ")))")
            }

            guard !result.parameters[place].is_saved else
            {
               throw ManifestError("\(at): \(JsonText.repr(name)) is a save parameter: its values come from play " +
                                   "(its start is its \"default\")")
            }

            result.values[place][entry] = try values.value(result.parameters[place], value, "\(at) \(name)")
         }
      }

      return overrides
   }

   // -- the habitat --------------------------------------------------------------------------------------------------

   private mutating func habitat(_ overrides: [CompiledBestiary.Override?]) throws -> CompiledBestiary.Habitat?
   {
      guard let function = result.function(.habitat) else
      {
         return nil
      }

      guard let world else
      {
         throw ManifestError("\(file): the \(JsonText.repr(function.name)) function reads the world's encounter " +
                             "tables, but the project names no world (\"maps\")")
      }

      let tables = try world.tables(result.areas)
      result.warnings += tables.unplaced.map {
         "\(file): warning: map \(JsonText.repr($0)) has encounter tables but is in no area (its species are left " +
         "out of the habitat)"
      }
      var habitat = CompiledBestiary.Habitat(overrides: overrides, methods: tables.methods,
                                             conditions: tables.conditions, tier_names: function.tiers.map(\.name))

      for (entry, change) in zip(result.entries, overrides)
      {
         var found = try entry.species.flatMap { tables.found[try BestiaryWorld.species_key($0)] } ?? [:]

         if !function.tiers.isEmpty
         {
            found = found.mapValues { record in
               var record = record
               record.tiers = record.shares.map { BestiaryCompiler.tier($0, function.tiers) }
               return record
            }
         }

         habitat.computed.append(found.values.sorted { $0.area < $1.area })
         change?.remove.forEach { found[$0] = nil }
         change?.add.forEach { area in
            found[area] = found[area] ?? CompiledBestiary.HabitatRecord(area: area, methods: 0, conditions: 0)
         }
         let is_hidden = change?.is_hidden == true
         habitat.records.append(is_hidden ? [] : found.values.sorted { $0.area < $1.area })
         habitat.is_hidden.append(is_hidden)
      }

      let records = habitat.records.reduce(0) { $0 + $1.count }
      let tier_values = habitat.records.joined().reduce(0) { $0 + $1.tiers.count }

      guard records <= BestiaryFormat.MAX_RECORDS else
      {
         throw ManifestError("\(file): \(records) habitat records; at most \(BestiaryFormat.MAX_RECORDS)")
      }

      guard tier_values <= BestiaryFormat.MAX_RECORDS else
      {
         throw ManifestError("\(file): \(tier_values) habitat tier values; at most \(BestiaryFormat.MAX_RECORDS)")
      }

      return habitat
   }

   /// The first tier whose least share a share reaches, else the rarest.
   private static func tier(_ share: Fraction, _ tiers: [CompiledBestiary.Tier]) -> Int
   {
      return tiers.firstIndex { share >= $0.least } ?? tiers.count - 1
   }

   // -- battle data --------------------------------------------------------------------------------------------------

   /// The unowned held items of every entry's species.
   private func held_items(_ function: CompiledBestiary.Function) throws -> CompiledBestiary.HeldItems
   {
      let name = JsonText.repr(function.name)

      guard let battle else
      {
         throw ManifestError("\(file): the \(name) function reads the battle manifest's species, but the project " +
                             "names no battle manifest (\"battle\")")
      }

      let (items, table) = try naming("\(file): \(name)") {
         let data = try BattleManifest.read(battle, sources)
         return (data.objects("items").map { $0.text("name") ?? "" },
                 try UnownedItems.table(data, Files.name(of: battle), structure_where: "structure"))
      }

      guard let table else
      {
         return CompiledBestiary.HeldItems(out_of: 1, records: result.entries.map { _ in [] })
      }

      let by_key = Dictionary(try table.by_species.entries.map { (try BestiaryWorld.species_key($0), $1) },
                              uniquingKeysWith: { _, last in last })
      let records = try result.entries.map { entry in
         try (entry.species.flatMap { by_key[try BestiaryWorld.species_key($0)] } ?? []).map {
            CompiledBestiary.HeldItem(item: items[$0.item - 1], share: $0.share,
                                      chance: Fraction($0.share, table.out_of))
         }
      }
      let count = records.reduce(0) { $0 + $1.count }

      guard count <= BestiaryFormat.MAX_RECORDS else
      {
         throw ManifestError("\(file): \(count) held item records; at most \(BestiaryFormat.MAX_RECORDS)")
      }

      return CompiledBestiary.HeldItems(out_of: table.out_of, records: records)
   }

   /// The battle data's moves, or nil without battle data.
   private func moves() throws -> [String]?
   {
      return try battle.map { path in
         try naming("battle \(Files.name(of: path))") {
            try BattleManifest.read(path, sources).objects("moves").map { $0["name"].words }
         }
      }
   }
}
