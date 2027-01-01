import Foundation

/// A game's bestiary being edited, with the project, the world and the battle data it reads.
///
/// The compiler is the authority for what a manifest may hold. Every edit runs through `change`: what compiled before
/// it and does not after it is refused.
public final class Bestiary
{
   /// The project manifest's keys of the files the bestiary reads.
   private enum Key
   {
      static let WORLD = "maps"
      static let BATTLE = "battle"
      static let ENCOUNTERS = "encounters"
   }

   /// What a map holds that only drawing it needs: the bestiary's compiler never looks at it.
   private static let MAP_CONTENT = ["chunks", "metatiles", "layers", "border", "objects", "warps", "triggers", "signs"]

   /// The game's reference/project.json.
   public let project: Document

   /// The bestiary manifest.
   public let file: Document
   private let files: GameManifests
   private let engine: () throws -> String

   private var compiled: (key: [String], result: Compiled<CompiledBestiary>)?
   private var engine_page: CodePage?

   /// - Parameters:
   ///   - files: the game's other manifests.
   ///   - engine: finds the engine's folder, for the code page of games that name none.
   init(project: Document, file: Document, files: GameManifests, engine: @escaping () throws -> String)
   {
      self.project = project
      self.file = file
      self.files = files
      self.engine = engine
   }

   /// The manifest. Change it only inside `change`.
   public var data: JsonObject { file.data }
   public var name: String { Files.name(of: file.path) }

   /// Its documents with unsaved changes.
   public var unsaved: [Document] { [file, project].filter(\.dirty) }

   // -- the game's other files ---------------------------------------------------------------------------------------

   private func named_file(_ key: String) -> String?
   {
      return (try? ProjectManifest.files(project.data, at: project.path))?[key]
   }

   /// The game's world, or nil.
   public var world_path: String? { named_file(Key.WORLD) }

   /// The battle manifest species come from: the project's, else the world's.
   public var battle_path: String?
   {
      return named_file(Key.BATTLE) ?? world_path.flatMap { path in
         world_data?.text(Key.BATTLE).map { Files.join(Files.folder(of: path), $0) }
      }
   }

   private var world_data: JsonObject? { world_path.flatMap { try? files.read($0) } }

   /// The world's maps, in its order.
   public var map_names: [String] { world_data?.child("maps")?.keys ?? [] }

   private var map_paths: [(name: String, path: String)]
   {
      guard let world_path, let maps = world_data?.child("maps") else
      {
         return []
      }

      return maps.entries.compactMap { name, file in
         file.text.map { (name, Files.join(Files.folder(of: world_path), $0)) }
      }
   }

   /// The world's maps with encounter tables of their own.
   public var encounter_maps: [String]
   {
      return map_paths.filter { (try? files.read($0.path))?.text(Key.ENCOUNTERS) != nil }.map(\.name)
   }

   /// The maps with encounter tables that are in no area.
   public var unplaced_maps: [String]
   {
      let placed = Set(areas.flatMap { $0.texts("maps") })
      return encounter_maps.filter { !placed.contains($0) }
   }

   /// The battle data's species in the engine's order; none without battle data.
   public func species_names() throws -> [String]
   {
      guard let battle_path else
      {
         return []
      }

      do
      {
         return try Species(battle: battle_path, files.sources([file])).names
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// The battle data's moves in its order; none without battle data that can be read.
   public var move_names: [String]
   {
      return battle_path.flatMap { try? files.read($0) }?.objects("moves").compactMap { $0.text("name") } ?? []
   }

   // -- the manifest's lists -----------------------------------------------------------------------------------------

   public var entries: [JsonObject] { data.objects("entries") }
   public var entry_keys: [String] { entries.compactMap { $0.text("key") } }

   public func entry(_ key: String) throws -> JsonObject
   {
      return try find(entries, "key", key, "entry", "entries", entry_keys)
   }

   /// The dexes; a bestiary without any has the compiler's default one, which is not among them.
   public var dexes: [JsonObject] { data.objects("dexes") }
   public var dex_names: [String] { Bestiary.names(dexes) }

   public func dex(_ name: String) throws -> JsonObject { try find(dexes, "name", name, "dex", "dexes", dex_names) }

   /// The entries a dex numbers, in its order. Those of a dex that follows the habitat under its level are the compiled
   /// ones.
   public func dex_entries(_ name: String) throws -> [String]
   {
      let dex = try dex(name)

      if let listed = dex.array("entries")
      {
         return listed.texts
      }

      if let listed = dex.child("entries")
      {
         // Damaged, but its keys name the entries.
         return listed.keys
      }

      guard dex.text("entries") == BestiaryFormat.HABITAT_ENTRIES, let compiled = result.value else
      {
         return entry_keys
      }

      let numbers = compiled.dexes.first { $0.name == name }?.entries
      return numbers?.map { compiled.entries[$0 - 1].key } ?? entry_keys
   }

   public var parameters: [JsonObject] { data.objects("parameters") }
   public var parameter_names: [String] { Bestiary.names(parameters) }

   public func parameter(_ name: String) throws -> JsonObject
   {
      return try find(parameters, "name", name, "parameter", "parameters", parameter_names)
   }

   public var areas: [JsonObject] { data.objects("areas") }
   public var area_names: [String] { Bestiary.names(areas) }

   public func area(_ name: String) throws -> JsonObject { try find(areas, "name", name, "area", "areas", area_names) }

   /// The areas each map of the world is in.
   public var areas_of_maps: OrderedMap<String, [String]>
   {
      var found = OrderedMap(map_names.map { ($0, [String]()) })

      for area in areas
      {
         for map in area.texts("maps")
         {
            found[map] = (found[map] ?? []) + [area["name"].words]
         }
      }

      return found
   }

   public var functions: [JsonObject] { data.objects("functions") }

   func function(_ kind: BestiaryFormat.FunctionKind) -> JsonObject?
   {
      return functions.first { $0.text("kind") == kind.rawValue }
   }

   func function_name(_ kind: BestiaryFormat.FunctionKind) -> String? { function(kind)?.text("name") }

   /// What a reveal rule may show: the parameters, then the functions but the reveal one.
   public var subjects: [String]
   {
      return parameter_names + Bestiary.names(functions.filter { $0.text("kind") != "reveal" })
   }

   /// The parameters a condition may count: the numbers a save keeps.
   public var counters: [String]
   {
      return Bestiary.names(parameters.filter {
         $0.text("storage") == BestiaryFormat.SAVE && $0.text("kind") == BestiaryFormat.ValueKind.number.rawValue
      })
   }

   /// An entry's values as the manifest gives them.
   public func values(_ key: String) -> JsonObject { data.child("values")?.child(key) ?? JsonObject() }

   static func names(_ objects: [JsonObject]) -> [String] { objects.map { $0["name"].words } }

   private func find(_ objects: [JsonObject], _ key: String, _ name: String, _ what: String, _ all: String,
                     _ known: [String]) throws -> JsonObject
   {
      guard let found = objects.first(where: { $0.text(key) == name }) else
      {
         let listed = known.isEmpty ? "none" : known.joined(separator: ", ")
         throw DocumentError("no \(what) \(JsonText.repr(name)) (\(all): \(listed))")
      }

      return found
   }

   // -- compiling ----------------------------------------------------------------------------------------------------

   /// The compiled bestiary, or why there is none.
   public var result: Compiled<CompiledBestiary>
   {
      let key = state

      if let compiled, compiled.key == key
      {
         return compiled.result
      }

      let result = compile()
      compiled = (key, result)
      return result
   }

   /// Why it does not compile, or nil.
   public var error: String? { result.error }

   private var state: [String]
   {
      return ["\(file.revision)", "\(project.revision)"] +
             files.state([world_path, battle_path, project.path].compactMap { $0 })
   }

   /// Forgets what was compiled: other programs may have changed files.
   public func forget() { compiled = nil }

   private func compile() -> Compiled<CompiledBestiary>
   {
      return Compiled {
         let page = try page()
         let named = try ProjectManifest.files(project.data, at: project.path)
         var sources = files.sources([file, project])

         // Maps without what only drawing them needs: a large world has hundreds.
         for (_, path) in map_paths
         {
            if let map = try? files.read(path).shallow_copy()
            {
               Bestiary.MAP_CONTENT.forEach(map.remove)
               sources.documents[path] = .object(map)
            }
         }

         return try BestiaryCompiler.compile(file.path, world: named[Key.WORLD], battle: battle_path, page: page,
                                             dex_entries: project.data.child("dex")?.integer("entries"), sources)
      }
   }

   private func page() throws -> CodePage
   {
      if let own = try ProjectManifest.code_page(project.data, at: project.path)
      {
         return own
      }

      let page = try engine_page ?? EngineFolder.default_page(try engine())
      engine_page = page
      return page
   }

   /// Makes one undo step of changes. A bestiary that compiled before them and does not after them is put back, and the
   /// compiler's message is thrown.
   @discardableResult
   public func change<Value>(_ label: String, _ changes: (JsonObject) throws -> Value) throws -> Value
   {
      let compiled_before = error == nil
      var made: Value?
      var fresh: Compiled<CompiledBestiary>?

      try file.edit(label)
      {
         made = try changes(data)

         if compiled_before
         {
            let result = compile()

            if let error = result.error
            {
               throw DocumentError(error)
            }

            fresh = result
         }
      }

      compiled = fresh.map { (state, $0) }
      return made!
   }

   /// Refuses a bestiary that does not compile.
   func check() throws
   {
      if let error = compile().error
      {
         throw DocumentError(error)
      }
   }

   /// What is wrong: the compiler's refusal and its warnings.
   public var problems: [(is_error: Bool, text: String)]
   {
      let mark = ": warning: "

      switch result
      {
         case .failed(let error):
            return [(true, error)]

         case .ready(let bestiary):
            return bestiary.warnings.map { warning in
               let parts = warning.components(separatedBy: mark)
               return (false, parts[0] + (parts.count > 1 ? ": " + parts.dropFirst().joined(separator: mark) : ""))
            }
      }
   }
}
