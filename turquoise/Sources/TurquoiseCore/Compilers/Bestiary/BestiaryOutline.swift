/// Reads the parts of a bestiary manifest that need no other file.
struct BestiaryOutline
{
   /// The manifest's file name, which messages start with.
   let file: String

   // -- the file -----------------------------------------------------------------------------------------------------

   /// Reads a manifest and checks its schema and keys.
   static func load(_ path: String, _ sources: ManifestSources) throws -> JsonObject
   {
      let file = Files.name(of: path)
      let given = try sources.load(path, file)
      given.object?.remove(Manifests.EXTENSION_KEY)
      given.object?.objects("areas").forEach { $0.remove(Manifests.EXTENSION_KEY) }
      let data = try BestiaryFormat.check_keys(given, BestiaryFormat.FILE_KEYS, file)

      guard data.text("schema") == BestiaryFormat.SCHEMA else
      {
         throw ManifestError("\(file): schema must be '\(BestiaryFormat.SCHEMA)'")
      }

      return data
   }

   // -- entries ------------------------------------------------------------------------------------------------------

   func entries(_ value: Json) throws -> [CompiledBestiary.Entry]
   {
      guard let listed = value.array, (1...BestiaryFormat.MAX_ENTRIES).contains(listed.count) else
      {
         throw ManifestError("\(file): entries lists 1 to \(BestiaryFormat.MAX_ENTRIES) entries")
      }

      var keys: Set<String> = []
      return try listed.items.enumerated().map { i, value in
         let at = "\(file): entries[\(i)]"
         let given = try BestiaryFormat.check_keys(value, BestiaryFormat.ENTRY_KEYS, at)
         let key = try BestiaryFormat.name(given, "key", at, &keys)

         guard given["species"].is_null || given.text("species")?.is_blank == false else
         {
            throw ManifestError("\(at) (\(key)): species names a species of the battle manifest")
         }

         return CompiledBestiary.Entry(key: key, species: given.text("species"))
      }
   }

   // -- areas --------------------------------------------------------------------------------------------------------

   /// - Parameter world_maps: the world's maps; nil: there is no world, and map names are not checked.
   func areas(_ value: Json, world_maps: [String]?) throws -> [CompiledBestiary.Area]
   {
      guard let listed = (value.is_null ? [] : value).array, listed.count <= BestiaryFormat.MAX_AREAS else
      {
         throw ManifestError("\(file): areas lists up to \(BestiaryFormat.MAX_AREAS) areas")
      }

      let known = world_maps.map(Set.init)
      var names: Set<String> = []
      return try listed.items.enumerated().map { i, value in
         let at = "\(file): areas[\(i)]"
         let given = try BestiaryFormat.check_keys(value, BestiaryFormat.AREA_KEYS, at)
         let name = try BestiaryFormat.name(given, "name", at, &names)

         guard let maps = given.get("maps", missing: []).array, maps.texts.count == maps.count,
               Set(maps.texts).count == maps.count else
         {
            throw ManifestError("\(at) (\(name)): maps lists the world's map names, each once")
         }

         if let known, let unknown = maps.texts.first(where: { !known.contains($0) })
         {
            throw ManifestError("\(at) (\(name)): unknown map \(JsonText.repr(unknown)) (the world's: " +
                                "\((world_maps ?? []).joined(separator: ", ")))")
         }

         return CompiledBestiary.Area(name: name, maps: maps.texts)
      }
   }

   // -- dexes --------------------------------------------------------------------------------------------------------

   func dexes(_ value: Json, _ entries: [CompiledBestiary.Entry]) throws -> [CompiledBestiary.Dex]
   {
      let given: Json = value.is_null ? [["name": .string(BestiaryFormat.DEFAULT_DEX),
                                          "entries": .string(BestiaryFormat.ALL_ENTRIES)]] : value

      guard let listed = given.array, (1...BestiaryFormat.MAX_DEXES).contains(listed.count) else
      {
         throw ManifestError("\(file): dexes lists 1 to \(BestiaryFormat.MAX_DEXES) dexes")
      }

      let numbers = Dictionary(uniqueKeysWithValues: entries.enumerated().map { ($1.key, $0 + 1) })
      var names: Set<String> = []
      return try listed.items.enumerated().map { i, value in
         let at = "\(file): dexes[\(i)]"
         let given = try BestiaryFormat.check_keys(value, BestiaryFormat.DEX_KEYS, at)
         let name = try BestiaryFormat.name(given, "name", at, &names)
         let scope = try scope(given["scope"], "\(at) (\(name))")
         let listed = given.get("entries", missing: .string(BestiaryFormat.ALL_ENTRIES))
         let is_from_habitat = listed.text == BestiaryFormat.HABITAT_ENTRIES

         guard !is_from_habitat || scope != nil else
         {
            throw ManifestError("\(at) (\(name)): entries \"\(BestiaryFormat.HABITAT_ENTRIES)\" needs a scope")
         }

         let all = is_from_habitat || listed.text == BestiaryFormat.ALL_ENTRIES
         return CompiledBestiary.Dex(name: name, entries: all ? nil : try dex(listed, numbers, "\(at) (\(name))"),
                                     is_from_habitat: is_from_habitat, scope: scope)
      }
   }

   private func scope(_ value: Json, _ where_: String) throws -> CompiledBestiary.Scope?
   {
      guard !value.is_null else
      {
         return nil
      }

      guard let given = value.object, given.count == 1, let (level, name) = given.entries.first(where: { _ in true }),
            let kind = TreeLevel.Kind(rawValue: level), let name = name.text else
      {
         throw ManifestError("\(where_): scope is {\"world\" | \"region\" | \"subregion\": a level's name}")
      }

      return CompiledBestiary.Scope(kind: kind, name: name)
   }

   /// A dex's own list as entry numbers.
   private func dex(_ value: Json, _ numbers: [String: Int], _ where_: String) throws -> [Int]
   {
      guard let listed = value.array, listed.count > 0 else
      {
         throw ManifestError("\(where_): entries is \"all\" or a list of entry keys")
      }

      var found: [Int] = []
      var seen: Set<Int> = []

      for key in listed.items
      {
         guard let number = try BestiaryFormat.look_up(key, numbers, file) else
         {
            throw ManifestError("\(where_): unknown entry \(JsonText.repr(key))")
         }

         guard seen.insert(number).inserted else
         {
            throw ManifestError("\(where_): entry \(JsonText.repr(key)) listed twice")
         }

         found.append(number)
      }

      return found
   }

   // -- functions ----------------------------------------------------------------------------------------------------

   func functions(_ value: Json) throws -> [CompiledBestiary.Function]
   {
      guard let listed = (value.is_null ? [] : value).array else
      {
         throw ManifestError("\(file): functions is a list")
      }

      var found: [CompiledBestiary.Function] = []
      var names: Set<String> = []

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(file): functions[\(i)]"

         guard let given = value.object else
         {
            throw ManifestError("\(at): expected an object")
         }

         let name = try BestiaryFormat.name(given, "name", at, &names)

         guard let kind = given.text("kind").flatMap(BestiaryFormat.FunctionKind.init) else
         {
            throw ManifestError("\(at) (\(name)): kind must be one of \(BestiaryFormat.FunctionKind.WORDS)")
         }

         try BestiaryFormat.check_keys(value, kind.keys, at)

         guard !found.contains(where: { $0.kind == kind }) else
         {
            throw ManifestError("\(at) (\(name)): a bestiary has at most one \(kind.rawValue) function")
         }

         let tiers = kind == .habitat ? try tiers(given["tiers"], "\(at) (\(name)) tiers") : []
         found.append(CompiledBestiary.Function(name: name, kind: kind, tiers: tiers, source: given))
      }

      return found
   }

   /// A habitat function's spawn-rarity tiers, the most common first.
   private func tiers(_ value: Json, _ where_: String) throws -> [CompiledBestiary.Tier]
   {
      guard !value.is_null else
      {
         return []
      }

      guard let listed = value.array, (1...BestiaryFormat.MAX_TIERS).contains(listed.count) else
      {
         throw ManifestError("\(where_): lists 1 to \(BestiaryFormat.MAX_TIERS) tiers, most common first")
      }

      var found: [CompiledBestiary.Tier] = []
      var names: Set<String> = []

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(where_)[\(i)]"
         let given = try BestiaryFormat.check_keys(value, BestiaryFormat.TIER_KEYS, at)
         let name = try BestiaryFormat.name(given, "name", at, &names)

         guard given.has("min") else
         {
            throw ManifestError("\(at) (\(name)): needs a min (the least share of a table, e.g. \"20%\", \"1/5\", " +
                                "0.2 or 0)")
         }

         let least = try EncounterCompiler.fraction(given["min"], "\(at) (\(name)) min")

         guard least <= Fraction(1, 1) else
         {
            throw ManifestError("\(at) (\(name)): min \(JsonText.repr(given["min"])) is above the whole table (1, " +
                                "\"100%\")")
         }

         if let last = found.last, least >= last.least
         {
            throw ManifestError("\(at) (\(name)): min must be below the tier before's (\(last.name)); tiers go from " +
                                "the most common to the rarest")
         }

         found.append(CompiledBestiary.Tier(name: name, least: least))
      }

      return found
   }
}
