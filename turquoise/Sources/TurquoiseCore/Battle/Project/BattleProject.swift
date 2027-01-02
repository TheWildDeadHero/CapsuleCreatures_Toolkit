/// A game's battle data being edited: the battle manifest (the content), the structure manifest and the ruleset it
/// names, and its effect sources.
///
/// The edit functions of this folder change the data inside `edit`, which makes one undo step of whatever they touch
/// and puts everything back when they refuse.
public final class BattleProject
{
   static let RULESET_FILE = "ruleset.json"
   static let STRUCTURE_FILE = "structure.json"
   static let RULESET_KEY = "ruleset"

   /// The content manifest's list of effect sources: paths relative to it.
   static let EFFECTS_KEY = "effects"

   /// A rename (or, without a new name, a removal) that files outside the battle data may have to follow.
   public struct Rename
   {
      /// The list of the entry, as `BattleEntries.KINDS` names it.
      public let kind: String
      public let old: String
      public let new: String?

      /// What the undo step is called.
      public let label: String
   }

   /// Follows a rename in a file outside the battle data (the bestiary's, a connector's), through `follower`.
   /// Returns the places that name the entry; without a new name nothing changes.
   public typealias RenameHook = (BattleProject, Rename) throws -> [String]

   /// The battle manifest, the content.
   public let battle: Document
   public let ruleset: Document
   public let structure: Document

   /// The game's code page.
   public let page: CodePage

   /// What renames call besides the battle data's own references.
   public var rename_hooks: [RenameHook] = []

   /// The documents the program's other pages have open: a rename follows into those, so no page undoes it by saving.
   weak var neighbours: PluginStore?

   /// The game's files as a rename follows into them.
   private(set) lazy var files = BattleFiles(self)

   /// The game's scripts while another page has them open, with what is typed there.
   var open_scripts: OpenScripts?

   /// Every effect source opened or started, by its path as the manifest lists it.
   private var known_sources: [String: Document]

   /// The bench scenarios open as documents, by full path: a rename follows into them.
   public private(set) var scenarios: OrderedMap<String, Document> = OrderedMap()

   /// Files of the game a rename followed into, by full path.
   public private(set) var followers: OrderedMap<String, Document> = OrderedMap()

   /// The last compile for each platform.
   private var compiles: [String: (revisions: [Int], result: Result<CompiledBattle, Error>)] = [:]

   /// The last check of the effect logic with the revisions it saw.
   var checked_logic: (revisions: [Int], result: LogicCheck)?

   /// The effect sources' last parses.
   var parsed_sources: [ObjectIdentifier: LogicSource.Cached] = [:]

   init(_ battle: Document, _ ruleset: Document, _ structure: Document, _ effects: [String: Document],
        page: CodePage)
   {
      self.battle = battle
      self.ruleset = ruleset
      self.structure = structure
      self.page = page
      known_sources = effects
   }

   // -- opening ------------------------------------------------------------------------------------------------------

   /// The code page of the game a file belongs to; the engine's own when the game names none.
   static func code_page(of path: String) throws -> CodePage
   {
      if let project = ProjectManifest.find(for: path), let data = try? JsonText.load(project),
         let page = try ProjectManifest.code_page(data, at: project)
      {
         return page
      }

      return try EngineFolder.default_page(try EngineFolder.find(for: path))
   }

   /// A file the battle manifest names, relative to it.
   private static func named_file(_ battle: Document, _ name: Json, _ what: String) throws -> String
   {
      guard let text = name.text, !text.trimmed.isEmpty, !text.hasPrefix("/") else
      {
         throw DocumentError("\(Files.name(of: battle.path)): \(what) must be a path relative to it, got " +
                             JsonText.repr(name))
      }

      return Files.full_path(Files.join(Files.folder(of: battle.path), text))
   }

   /// Opens a manifest the battle names, or starts it; the next save then writes it.
   private static func open_or_start(_ path: String, _ schema: String,
                                     _ start: () -> JsonObject) throws -> Document
   {
      guard !Files.exists(path) else
      {
         return try Document.open(path, schema: schema)
      }

      let started = try Document(data: start(), path: path, schema: schema)
      started.mark_unsaved()
      return started
   }

   private static func open_effects(_ battle: Document) throws -> [String: Document]
   {
      let place = battle.path

      guard let listed = battle.data.get(EFFECTS_KEY, missing: []).array else
      {
         throw DocumentError("\(place): \(EFFECTS_KEY) must list effect sources (paths ending in " +
                             "\(EffectSource.SUFFIX))")
      }

      var effects: [String: Document] = [:]

      for value in listed.items
      {
         let path = try named_file(battle, value, EFFECTS_KEY)
         let name = value.text ?? ""

         guard name.hasSuffix(EffectSource.SUFFIX) else
         {
            throw DocumentError("\(place): effect sources end in \(EffectSource.SUFFIX), got \(JsonText.repr(name))")
         }

         guard effects[name] == nil else
         {
            throw DocumentError("\(place): \(name) is listed twice")
         }

         if Files.exists(path)
         {
            effects[name] = try EffectSource.open(path)
         }
         else
         {
            effects[name] = try EffectSource.document("", path: path)
            effects[name]?.mark_unsaved()
         }
      }

      return effects
   }

   /// Opens a battle manifest and the files it names. A named file that does not exist yet starts empty.
   /// - Parameter page: the game's code page, or nil to read the one its project names.
   public static func open(_ path: String, page: CodePage? = nil) throws -> BattleProject
   {
      let battle = try Document.open(path, schema: BattleManifest.SCHEMA)

      guard let name = battle.data.text(RULESET_KEY) else
      {
         throw DocumentError("\(battle.path): ruleset must name a \(RulesetLanguage.SCHEMA) file")
      }

      let ruleset_path = Files.full_path(Files.join(Files.folder(of: battle.path), name))
      let ruleset = try open_or_start(ruleset_path, RulesetLanguage.SCHEMA, BlankBattle.ruleset)

      if battle.data[BattleManifest.STRUCTURE_KEY].is_null
      {
         let inline = BattleManifest.STRUCTURE_KEYS.filter(battle.data.has)
         throw inline.isEmpty
            ? DocumentError("\(battle.path): \(BattleManifest.STRUCTURE_KEY) must name a " +
                            "\(BattleManifest.STRUCTURE_SCHEMA) file")
            : BattleSplit.needed(battle.path, inline)
      }

      let structure_path = try named_file(battle, battle.data[BattleManifest.STRUCTURE_KEY],
                                          BattleManifest.STRUCTURE_KEY)
      let structure = try open_or_start(structure_path, BattleManifest.STRUCTURE_SCHEMA)
      {
         JsonObject([("schema", .string(BattleManifest.STRUCTURE_SCHEMA))])
      }

      return BattleProject(battle, ruleset, structure, try open_effects(battle),
                           page: try page ?? code_page(of: battle.path))
   }

   /// Starts new battle data from the Blank template: writes battle.json, structure.json and ruleset.json.
   public static func create(_ path: String, name: String = "battle", page: CodePage? = nil) throws -> BattleProject
   {
      let folder = Files.folder(of: Files.full_path(path))
      let ruleset_path = Files.join(folder, RULESET_FILE)
      let structure_path = Files.join(folder, STRUCTURE_FILE)

      if let existing = [path, structure_path, ruleset_path].first(where: Files.exists)
      {
         throw DocumentError("\(existing) already exists")
      }

      let content = BlankBattle.battle()
      content["id"] = .string(name)
      let battle = try Document(data: content, path: path, schema: BattleManifest.SCHEMA)
      let structure = try Document(data: BlankBattle.structure(), path: structure_path,
                                   schema: BattleManifest.STRUCTURE_SCHEMA)
      let ruleset = try Document(data: BlankBattle.ruleset(), path: ruleset_path, schema: RulesetLanguage.SCHEMA)
      try [structure, ruleset, battle].forEach { try $0.save() }
      return BattleProject(battle, ruleset, structure, [:], page: try page ?? code_page(of: battle.path))
   }

   // -- documents ----------------------------------------------------------------------------------------------------

   /// The paths of the effect sources, as the battle manifest lists them. A source whose listing is undone is none.
   public var effect_paths: [String]
   {
      return battle.data.texts(BattleProject.EFFECTS_KEY).filter { known_sources[$0] != nil }
   }

   /// The effect sources in the manifest's order.
   public var effects: [(path: String, source: Document)]
   {
      return effect_paths.compactMap { path in known_sources[path].map { (path, $0) } }
   }

   /// An effect source by the path the manifest lists.
   public func effect_source(_ path: String) throws -> Document
   {
      guard effect_paths.contains(path), let source = known_sources[path] else
      {
         let known = effect_paths.isEmpty ? "none" : BattleChecks.listed(effect_paths)
         throw DocumentError("no effect source \(JsonText.repr(path)) (sources: \(known))")
      }

      return source
   }

   /// Lists a new, empty effect source in the battle manifest; the next save writes it. Call it inside `edit`.
   func start_effect_source(_ path: String) throws -> Document
   {
      battle.data.array_or_new(BattleProject.EFFECTS_KEY).append(.string(path))
      let full_path = Files.full_path(Files.join(Files.folder(of: battle.path), path))
      let source = try known_sources[path] ?? EffectSource.document("", path: full_path)
      source.mark_unsaved()
      known_sources[path] = source
      return source
   }

   /// The battle manifest, the ruleset, the structure manifest and the effect sources.
   public var documents: [Document] { [battle, ruleset, structure] + effects.map(\.source) }

   /// Every document that may have unsaved changes: `documents`, the open scenarios and the followers.
   public var edited_documents: [Document] { documents + scenarios.values + followers.values }

   /// A bench scenario, opened once and kept.
   public func scenario(_ path: String) throws -> Document
   {
      let full_path = Files.full_path(path)
      let opened = try scenarios[full_path] ?? BenchScenario.open(full_path)
      scenarios[full_path] = opened
      return opened
   }

   /// A file of the game a rename follows into: one of the battle data's own documents, or one opened once and kept.
   public func follower(_ path: String, schema: String) throws -> Document
   {
      let full_path = Files.full_path(path)

      if let own = documents.first(where: { $0.path == full_path })
      {
         return own
      }

      if let open = followers[full_path]
      {
         return open
      }

      if let shared = try neighbours?.document(full_path)
      {
         guard shared.schema == schema else
         {
            throw DocumentError("\(full_path) is open as \(shared.schema), not \(schema)")
         }

         return shared
      }

      let opened = try Document.open(full_path, schema: schema)
      followers[full_path] = opened
      return opened
   }

   /// A source of the game's scripts, opened once and kept.
   func script_source(_ path: String) throws -> Document
   {
      let full_path = Files.full_path(path)
      let opened = try followers[full_path] ?? EffectSource.open(full_path)
      followers[full_path] = opened
      return opened
   }

   /// The text of a source of the game's scripts as it is edited now.
   func script_text(_ path: String) throws -> String
   {
      return try open_scripts?.text(Files.full_path(path)) ?? EffectSource.text(of: script_source(path))
   }

   public var dirty: Bool { edited_documents.contains(where: \.dirty) }

   /// Saves every document with changes.
   public func save_all() throws { try edited_documents.filter(\.dirty).forEach { try $0.save() } }

   // -- the data -----------------------------------------------------------------------------------------------------

   /// The document that holds a manifest key.
   public func part_of(_ key: String) -> Document
   {
      return BattleManifest.STRUCTURE_KEYS.contains(key) ? structure : battle
   }

   /// The manifest that holds a key. Change it only inside `edit`.
   public func data_of(_ key: String) -> JsonObject { part_of(key).data }

   /// Both manifests' keys in one object. The sections are the documents' own: a change inside one changes it.
   func merged() -> JsonObject
   {
      let both = battle.data.shallow_copy()

      for (key, value) in structure.data.entries where key != "schema"
      {
         both[key] = value
      }

      return both
   }

   /// Changes the battle data as one undo step, together with the effect sources and scenarios that follow. When the
   /// changes throw, everything is as it was.
   public func edit<Value>(_ label: String, _ changes: () throws -> Value) throws -> Value
   {
      var made: Value?

      try EditGroup.run(label)
      {
         try battle.edit(label) { try structure.edit(label) { made = try changes() } }
      }

      return made!
   }

   /// Changes the ruleset as one undo step, with whatever of the battle data follows it.
   public func edit_ruleset<Value>(_ label: String, _ changes: () throws -> Value) throws -> Value
   {
      return try edit(label)
      {
         var made: Value?
         try ruleset.edit(label) { made = try changes() }
         return made!
      }
   }

   // -- compiling ----------------------------------------------------------------------------------------------------

   var revisions: [Int] { documents.map(\.revision) + [battle.data.array(BattleProject.EFFECTS_KEY)?.count ?? 0] }

   /// What the compiler reads in place of the files, so unsaved edits count.
   func sources() -> ManifestSources
   {
      let manifests = [battle, ruleset, structure].map { ($0.path, Json.object($0.data)) }
      let texts = effects.map { ($0.source.path, Json.string(EffectSource.text(of: $0.source))) }
      return ManifestSources(Dictionary(manifests + texts, uniquingKeysWith: { $1 }))
   }

   /// The game's scripts manifest, whose placeholders the battle's texts may use.
   func scripts_manifest() -> String?
   {
      guard let project = ProjectManifest.find(for: battle.path), let data = try? JsonText.load(project),
            let path = try? ProjectManifest.files(data, at: project)["scripts"], Files.exists(path) else
      {
         return nil
      }

      return path
   }

   /// What a compile of the data as it is now reads.
   func inputs(platform: String? = nil) -> CompiledBattle.Inputs
   {
      var inputs = CompiledBattle.Inputs(page: page)
      inputs.sources = sources()
      inputs.platform = platform ?? BattlePlatform.DEFAULT_PLATFORM

      if let scripts = scripts_manifest()
      {
         inputs.scripts_name = Files.name(of: scripts)
         let (page, name) = (page, Files.name(of: battle.path))

         inputs.field =
         {
            do
            {
               let manifest = try JsonText.load(scripts)

               guard manifest.has(ScriptProject.PLACEHOLDERS) else
               {
                  return nil
               }

               let names = try ScriptBattle(roles_of: manifest, at: scripts)
               return try ScriptPlaceholders(manifest, page: page, names).field?.placeholders
            }
            catch
            {
               let reason = (error as? ScriptError)?.reason ?? words(for: error)
               throw ManifestError("\(name): scripts \(Files.name(of: scripts)): \(reason)")
            }
         }
      }

      return inputs
   }

   /// Compiles the data as it is now; the answer is kept until an edit.
   /// - Parameter platform: the console, or nil for the engine's default.
   /// - Throws: the first problem, worded as the engine's compiler does it.
   public func compiled(for platform: String? = nil) throws -> CompiledBattle
   {
      let key = platform ?? ""

      if let kept = compiles[key], kept.revisions == revisions
      {
         return try kept.result.get()
      }

      let result = Result { try CompiledBattle(battle.path, inputs(platform: platform)) }
      compiles[key] = (revisions, result)
      return try result.get()
   }

   /// The first problem of the data, or nil when it compiles.
   public func problem(for platform: String? = nil) -> String?
   {
      do
      {
         _ = try compiled(for: platform)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// The first problem of what the documents hold right now. Inside `edit` the revisions have not moved yet, so
   /// `problem` would answer for the data before it.
   func problem_now() -> String?
   {
      do
      {
         _ = try CompiledBattle(battle.path, inputs())
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// The platforms the game builds for.
   public func targets() throws -> [String] { try StatEdits.project_targets(battle.path) }

   /// The first problem on each platform the game builds for, or on the given ones.
   public func target_problems(_ chosen: [String]? = nil) -> [String]
   {
      do
      {
         return try (chosen ?? targets()).compactMap { platform in problem(for: platform).map { "\(platform): \($0)" } }
      }
      catch
      {
         return [words(for: error)]
      }
   }
}
