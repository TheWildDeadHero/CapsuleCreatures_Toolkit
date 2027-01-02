/// The Bestiary page: the game's entries with their values, the dexes that number them, the areas they live in, and
/// what the player learns of them.
public final class BestiaryPage: StudioPage
{
   /// The ids of its tabs.
   public enum Part
   {
      public static let ENTRIES = "bestiary entries"
      public static let DEXES = "dexes"
      public static let PARAMETERS = "parameters"
      public static let AREAS = "bestiary areas"
      public static let HABITAT = "habitat"
      public static let REVEAL = "reveal"
      public static let HELD_ITEMS = "held items of entries"
      public static let RESEARCH = "research"
   }

   private typealias Page = (id: String, title: String, panel: BestiaryPanel)

   private static let FILE_KEY = "bestiary"

   /// Most problems listed under the tabs.
   private static let MAX_PROBLEMS = 8
   private static let PROBLEMS_HEIGHT = 70.0

   private let shipped_engine: String?
   private let workspace: Workspace

   /// The project manifest of the open game, or nil.
   var game: () -> String? = { nil }

   /// The other pages, whose unsaved changes count here too.
   var other_pages: () -> [StudioPage] = { [] }

   /// The world the World page has open, or nil.
   var open_world: () -> World? = { nil }

   /// The open game's plugins, or nil.
   var plugins: () -> GamePlugins? = { nil }

   private(set) var bestiary: Bestiary?

   /// Why there is no bestiary, or nil.
   private var problem: String?

   /// A bestiary made here that the project manifest names no more, for when that is done again.
   private var set_aside: Bestiary?

   private lazy var files = GameManifests { [weak self] in self?.changed_documents ?? [] }
   private var pages: [Page] = []
   private(set) var part = Part.ENTRIES

   /// The world read for the map's pictures when the World page has none.
   private var own_world: World?

   /// What the plugins' checks say of the bestiary.
   private let findings = KeptAnswer()

   /// - Parameter shipped_engine: the engine folder inside the application, or nil.
   public init(shipped_engine: String? = nil, workspace: Workspace = Workspace())
   {
      self.shipped_engine = shipped_engine
      self.workspace = workspace
      super.init()
   }

   public override var id: String { "bestiary" }
   public override var title: String { "Bestiary" }
   public override var file_key: String { BestiaryPage.FILE_KEY }
   public override var inner_panels: [Panel] { pages.map(\.panel) }
   private var panel: BestiaryPanel? { pages.first { $0.id == part }?.panel }

   // -- documents ----------------------------------------------------------------------------------------------------

   private var changed_documents: [Document]
   {
      var found = workspace.dirty

      for document in other_pages().flatMap(\.unsaved) where !found.contains(where: { $0 === document })
      {
         found.append(document)
      }

      return found
   }

   public override var dirty: Bool { bestiary?.file.dirty == true }
   public override var unsaved: [Document] { bestiary.map { [$0.file] }?.filter(\.dirty) ?? [] }

   public override func document(at path: String) throws -> Document?
   {
      return bestiary.flatMap { Files.real_path($0.file.path) == Files.real_path(path) ? $0.file : nil }
   }

   /// What Undo works on: the bestiary, then the project manifest while making the bestiary was its last step.
   private var undo_target: Document?
   {
      guard let bestiary, bestiary.file.undo_label == nil,
            bestiary.project.undo_label == BestiaryCreation.LABEL else
      {
         return bestiary?.file
      }

      return bestiary.project
   }

   /// What Redo works on: the project manifest while the bestiary made here is undone.
   private var redo_target: Document?
   {
      guard bestiary == nil, let set_aside, set_aside.project.redo_label == BestiaryCreation.LABEL else
      {
         return bestiary?.file
      }

      return set_aside.project
   }

   public override var undo_label: String? { undo_target?.undo_label }
   public override var redo_label: String? { redo_target?.redo_label }

   public override func undo()
   {
      undo_target?.undo()
      settle()
      refresh()
   }

   public override func redo()
   {
      redo_target?.redo()
      settle()
      refresh()
   }

   public override func save() throws
   {
      let changed = bestiary?.unsaved ?? []
      try changed.forEach { try $0.save() }
      refresh()

      if !changed.isEmpty
      {
         say("Saved " + changed.map { Files.name(of: $0.path) }.joined(separator: ", "))
      }
   }

   // -- files --------------------------------------------------------------------------------------------------------

   private func engine(for path: String) -> () throws -> String
   {
      let shipped = shipped_engine
      return { try EngineFolder.find(for: path, shipped: shipped) }
   }

   public override func open_file(_ path: String) throws
   {
      guard let project = game() ?? ProjectManifest.find(for: path) else
      {
         throw DocumentError("\(Files.name(of: path)) is in no game (no reference/project.json names it)")
      }

      guard Files.exists(path) || workspace.find(path) != nil else
      {
         throw DocumentError("\(Files.name(of: project)): the bestiary \(Files.name(of: path)) does not exist")
      }

      let manifest = try workspace.open(project, schema: GameFile.PROJECT_SCHEMA, for: self)
      let file = try workspace.open(path, schema: BestiaryFormat.SCHEMA, for: self)
      show(Bestiary(project: manifest, file: file, files: files, engine: engine(for: project)))
   }

   /// Shows another bestiary, or none.
   private func show(_ next: Bestiary?)
   {
      bestiary = next
      problem = nil
      findings.forget()

      guard let next else
      {
         pages = []
         return
      }

      pages = [(Part.ENTRIES, "Entries", BestiaryEntriesPanel(next)),
               (Part.DEXES, "Dexes", BestiaryDexesPanel(next)),
               (Part.PARAMETERS, "Parameters", BestiaryParametersPanel(next)),
               (Part.AREAS, "Areas", BestiaryAreasPanel(next)),
               (Part.HABITAT, "Habitat", BestiaryHabitatPanel(next) { [weak self] in self?.world }),
               (Part.REVEAL, "Reveal", BestiaryRevealPanel(next)),
               (Part.HELD_ITEMS, "Held items", BestiaryHeldItemsPanel(next)),
               (Part.RESEARCH, "Research", BestiaryResearchPanel(next))]

      for panel in pages.map(\.panel)
      {
         panel.host = host
         panel.on_status = { [weak self] in self?.say($0) }
         panel.on_change = { [weak self] in self?.refresh() }
      }
   }

   public override func close_file()
   {
      (bestiary, set_aside, problem, pages, own_world) = (nil, nil, nil, [], nil)
      part = Part.ENTRIES
      workspace.release(self)
   }

   /// Other pages may have changed the files the bestiary reads, or which bestiary the game has.
   public override func appear()
   {
      own_world = nil
      bestiary?.forget()
      plugins()?.load_if_changed()
      settle()
      panel?.appear()
      refresh()
   }

   /// The world whose maps are drawn.
   private var world: World?
   {
      if let open = open_world()
      {
         return open
      }

      own_world = own_world ?? bestiary?.world_path.flatMap { try? World.open($0) }
      return own_world
   }

   /// Shows the bestiary the game names now: undo and the Project page may have changed it.
   private func settle()
   {
      guard let project = game() else
      {
         return
      }

      let data = workspace.find(project)?.data ?? (try? JsonText.load(project)) ?? JsonObject()
      let named = (try? ProjectManifest.files(data, at: project))?[BestiaryPage.FILE_KEY].map(Files.real_path)

      if let bestiary
      {
         guard Files.real_path(bestiary.file.path) != named else
         {
            return
         }

         // Undone: the file nothing names is not written. Else another one was named, which is opened below.
         set_aside = bestiary.project.redo_label == BestiaryCreation.LABEL ? bestiary : nil
         set_aside.map { workspace.drop($0.file) }
         show(nil)
      }

      guard let named else
      {
         return
      }

      if let made = set_aside, Files.real_path(made.file.path) == named
      {
         _ = workspace.adopt(made.file, for: self)
         set_aside = nil
         show(made)
         return
      }

      do
      {
         try open_file(named)
         move(to: named)
      }
      catch
      {
         show(nil)
         problem = words(for: error)
      }
   }

   // -- making a bestiary --------------------------------------------------------------------------------------------

   /// Makes a bestiary for the game: an entry for each species, one dex and the habitat.
   func make_bestiary()
   {
      attempt(BestiaryCreation.LABEL)
      {
         guard let project = game() else
         {
            throw DocumentError("the world is in no game (no reference/project.json names it)")
         }

         let manifest = try workspace.open(project, schema: GameFile.PROJECT_SCHEMA, for: self)
         let made = try BestiaryCreation.create(manifest, files, is_taken: { [workspace] in workspace.find($0) != nil },
                                                engine: engine(for: project))
         _ = workspace.adopt(made.file, for: self)
         set_aside = nil
         show(made)
         move(to: made.file.path)
         say("New bestiary \(made.name) (unsaved: Save all writes it and project.json)")
      }
   }

   // -- what follows from other pages --------------------------------------------------------------------------------

   /// The document of the bestiary the game names, opened for this page when it is not yet; nil without one.
   private func named_document() throws -> Document?
   {
      settle()
      return bestiary?.file
   }

   /// Follows a rename on the World page; inside that rename's undo step.
   public func follow(_ what: WorldName, _ old: String, _ new: String) throws
   {
      guard old != new, let document = try named_document() else
      {
         return
      }

      let label: String

      switch what
      {
         case .map: label = "Rename map \(old)"
         case .level(let kind): label = "Rename \(kind.rawValue) \(old)"
      }

      _ = try BestiaryFollow.change(document, label) { data, file in
         switch what
         {
            case .map: return BestiaryFollow.maps(data, file, old, to: new)
            case .level(let kind): return BestiaryFollow.levels(data, file, kind, old, to: new)
         }
      }
   }

   // -- plugins ------------------------------------------------------------------------------------------------------

   private func import_file(_ importer: PluginRegistry.BestiaryImporter)
   {
      guard let bestiary, let plugins = plugins(),
            let source = host.open_file(FileQuestion(importer.title, importer.extensions)) else
      {
         return
      }

      var report: [String] = []
      let is_done = attempt(importer.title)
      {
         let question = plugins.question("bestiary import", [("id", .string(importer.id)), ("file", .string(source))])
         let answer = try plugins.ask_now(question).object ?? JsonObject()
         report = answer.texts("report")
         try bestiary.change(importer.title) { data in
            let next = answer.child("data") ?? JsonObject()
            data.keys.forEach(data.remove)
            next.entries.forEach { data[$0] = $1 }
         }
      }

      if is_done, !report.isEmpty
      {
         say(report.joined(separator: "; "))
      }
   }

   private var plugin_problems: [(style: TextStyle, text: String)]
   {
      guard let bestiary, let plugins = plugins(), plugins.registry.has_bestiary_checks else
      {
         return []
      }

      let key = plugins.edits + "\(bestiary.file.revision)|\(bestiary.project.revision)"

      switch findings.get(key, plugins, { plugins.question("bestiary check") })
      {
         case .success(let found):
            return (found.array?.objects ?? []).map { finding in
               let level = finding.text("severity") ?? ""
               let plugin = finding.text("plugin").map { " [\($0)]" } ?? ""
               return (level == "error" ? .error : level == "warning" ? .warning : .normal,
                       "\(level): \(finding.text("message") ?? "")\(plugin)")
            }

         case .failure(let error):
            return [(.error, "error: \(words(for: error))")]

         case nil:
            return []
      }
   }

   // -- the view -----------------------------------------------------------------------------------------------------

   /// Brings a tab to the front.
   public func show(_ next: String)
   {
      part = next
      panel?.appear()
      refresh()
   }

   public override var parts: [PagePart] { pages.map { PagePart($0.id, $0.title) } }
   public override var front_part: String? { panel == nil ? nil : part }
   public override func show_part(_ id: String) { show(id) }

   public override func view() -> Node
   {
      guard let bestiary, let panel else
      {
         return empty_view
      }

      let count = "\(bestiary.entries.count) entries, \(bestiary.dexes.count) dexes, " +
                  "\(bestiary.parameters.count) parameters, \(bestiary.areas.count) areas"
      let battle = bestiary.battle_path.map(Files.name) ?? "(no battle data)"
      let importers = plugins()?.registry.bestiary_importers ?? []
      let tabs = Tabs(pages.map { Tabs.Tab($0.id, $0.title) }, selected: part,
                      content: Node(.embedded(panel)).with(key: part, fills: true)) { [self] in show($0) }
      return .column(
         .row(.label("\(bestiary.name): \(count); species from \(battle)").with(fills: true),
              bestiary.function(.habitat) != nil ? nil
                 : add_button("Add habitat function", "habitat",
                              "The areas each entry's species appears in, from the world's encounter tables"),
              bestiary.function(.held_items) != nil ? nil
                 : add_button("Add held items function", "held_items",
                              "Each entry's unowned held items, from its species in the battle data"),
              importers.isEmpty ? nil : Node(.menu_button("Import", importers.map { importer in
                 MenuEntry(importer.title) { [self] in import_file(importer) }
              })).with(tip: "Importers the game's plugins add")),
         Node(.tabs(tabs)).with(fills: true),
         problems_view(bestiary)).with(fills: true)
   }

   private var empty_view: Node
   {
      guard game() != nil else
      {
         return .column(.label("No bestiary", .heading), .label("No game is open: a bestiary belongs to a game."))
      }

      return .column(.label("No bestiary", .heading),
                     .label(problem ?? "The game names no bestiary (New bestiary... makes one)."),
                     .row(Node.button("New bestiary...", is_primary: true) { [self] in make_bestiary() }
                        .with(tip: "A bestiary for this game: an entry per species, one dex, the habitat function",
                              enabled: problem == nil)))
   }

   private func add_button(_ label: String, _ kind: String, _ tip: String) -> Node
   {
      return Node.button(label)
      { [self] in
         attempt(label) { try bestiary?.add_function(kind, kind: kind) }
      }.with(tip: tip)
   }

   private func problems_view(_ bestiary: Bestiary) -> Node
   {
      let found = bestiary.problems.map { problem -> (style: TextStyle, text: String) in
         (problem.is_error ? .error : .warning, "\(problem.is_error ? "error" : "warning"): \(problem.text)")
      } + plugin_problems

      guard !found.isEmpty else
      {
         return .label("The bestiary compiles.", .muted)
      }

      let more = found.count - BestiaryPage.MAX_PROBLEMS
      let lines = found.prefix(BestiaryPage.MAX_PROBLEMS).map { Node.label($0.text, $0.style) }
      return Node.scroll(.column(lines + (more > 0 ? [.label("... and \(more) more", .muted)] : [])))
         .with(key: "problems", height: BestiaryPage.PROBLEMS_HEIGHT)
   }
}
