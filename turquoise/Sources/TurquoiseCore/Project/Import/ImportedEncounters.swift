/// The encounter tables of imported maps, with the methods and conditions they name. Tables the other world shares
/// between maps are copied into each map's own.
struct ImportedEncounters
{
   private static let KEY = "encounters"
   private static let FOLDER = "encounters"

   private let world: World
   private let source: World
   private let plan: WorldImport.Plan

   init(_ task: WorldImport, _ plan: WorldImport.Plan)
   {
      world = task.world
      source = task.source
      self.plan = plan
   }

   /// A map's tables with the shared ones written out, or nil when it has none.
   private func tables(of map: String) throws -> [JsonObject]?
   {
      return try EncounterEdits.file(source, of: map).map { file in
         EncounterEdits.tables(file.data).map { table in
            let made = table.copy()

            if table.has("table")
            {
               let shared = EncounterEdits.resolved(source, table)
               made.remove("table")
               made["rate"] = shared.rate.is_null ? EncounterEdits.NEW_RATE : shared.rate.copy()
               made["entries"] = .array(JsonArray(shared.entries.map { .object($0.copy()) }))
            }

            return made
         }
      }
   }

   private static func conditions(_ table: JsonObject) -> [String]
   {
      return table.objects("entries").flatMap { entry in
         entry.texts("requires") + entry.texts("excludes") + entry.objects("modifiers").compactMap { $0.text("when") }
      }
   }

   /// Gives each new map its tables.
   /// - Returns: what was done.
   func run(_ maps: OrderedMap<String, JsonObject>) throws -> [String]
   {
      var files: [(map: String, tables: [JsonObject])] = []

      for (old, new) in plan.maps
      {
         maps[new]?.remove(ImportedEncounters.KEY)

         if let tables = try tables(of: old)
         {
            files.append((new, tables))
         }
      }

      guard !files.isEmpty else
      {
         return []
      }

      let lines = try add_names(files.flatMap(\.tables))

      for (map, tables) in files
      {
         let path = free_path(map)
         maps[map]?[ImportedEncounters.KEY] =
            .string(Files.relative(path, to: Files.folder(of: world.resolve("maps/\(map).json"))))
         let data = JsonObject([("schema", .string(EncounterCompiler.SCHEMA)), ("id", .string(PlainPath.stem(path))),
                                ("tables", .array(JsonArray(tables.map(Json.object))))])
         try world.adopt(path, EncounterCompiler.SCHEMA, data)
      }

      return ["encounters: tables of " + files.map(\.map).joined(separator: ", ") + lines.map { "; \($0)" }.joined()]
   }

   private func free_path(_ map: String) -> String
   {
      var path = world.resolve("\(ImportedEncounters.FOLDER)/\(map).json")
      var number = WorldImport.FIRST_NUMBER

      while world.is_taken(path)
      {
         path = world.resolve("\(ImportedEncounters.FOLDER)/\(map)_\(number).json")
         number += 1
      }

      return path
   }

   private static func battle(_ world: World) -> String?
   {
      return EncounterEdits.battle_file(world.file.data).map { Files.real_path(world.resolve($0)) }
   }

   /// Adds the methods and conditions the world lacks, and the battle data when it names none.
   private func add_names(_ tables: [JsonObject]) throws -> [String]
   {
      let data = world.file.data
      let (known_methods, known_conditions) = (EncounterEdits.method_names(data), EncounterEdits.conditions(data))
      let methods = tables.map { $0.text("method") ?? "" }.distinct().filter { !known_methods.contains($0) }
      let conditions = tables.flatMap(ImportedEncounters.conditions).distinct()
         .filter { !known_conditions.contains($0) }

      guard known_methods.count + methods.count <= EncounterCompiler.MAX_METHODS else
      {
         throw DocumentError("the world would have more than \(EncounterCompiler.MAX_METHODS) encounter methods")
      }

      guard known_conditions.count + conditions.count <= EncounterCompiler.MAX_CONDITIONS else
      {
         throw DocumentError("the world would have more than \(EncounterCompiler.MAX_CONDITIONS) encounter conditions")
      }

      let (theirs, ours) = (ImportedEncounters.battle(source), ImportedEncounters.battle(world))
      let battle = data["battle"].is_null
         ? theirs.map { Files.relative($0, to: Files.real_path(Files.folder(of: world.file.path))) }
         : nil
      var lines: [String] = []

      if battle == nil, let theirs, theirs != ours
      {
         lines.append("encounters: species are checked against this world's battle data (the source names other)")
      }

      if !methods.isEmpty || !conditions.isEmpty || battle != nil
      {
         try world.file.edit("Import encounters")
         {
            try methods.forEach(add_method)
            try conditions.forEach { try EncounterEdits.add_condition(data, $0) }
            battle.map { EncounterEdits.set_battle(data, $0) }
         }
      }

      lines += methods.isEmpty ? [] : ["encounter methods \(methods.joined(separator: ", "))"]
      lines += conditions.isEmpty ? [] : ["encounter conditions \(conditions.joined(separator: ", "))"]
      lines += battle.map { ["battle data \($0) (from the source world)"] } ?? []
      return lines
   }

   private func add_method(_ name: String) throws
   {
      let data = world.file.data
      let given = EncounterEdits.methods(source.file.data).last { $0.text("name") == name }
      let trigger = given.map(EncounterEdits.trigger) ?? EncounterCompiler.STEP
      let modes = ModeEdits.names(data)
      let vehicles = given?.texts("vehicles").filter(modes.contains) ?? []
      try EncounterEdits.add_method(data, name, trigger: trigger)

      if !vehicles.isEmpty
      {
         try EncounterEdits.set_method(data, name, trigger: trigger, vehicles: vehicles)
      }
   }
}
