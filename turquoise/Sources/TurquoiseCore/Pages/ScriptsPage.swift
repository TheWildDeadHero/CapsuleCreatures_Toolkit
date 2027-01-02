/// The Scripts page: a game's script sources, checked with the engine's rules while they are written.
///
/// On the left the outline, in the middle the sources with their problems below, on the right the settings of the
/// manifest and the placeholders of the texts (`PlaceholdersPanel`).
public final class ScriptsPage: StudioPage
{
   /// The keys of the page's controls.
   public enum Key
   {
      public static let OUTLINE = "outline"
      public static let SOURCE = "source"
      public static let PROBLEMS = "problems"
      public static let SETTINGS = "settings"
      public static let PLACEHOLDERS = "placeholders"
   }

   /// Seconds after the last key before the sources are checked again.
   private static let CHECK_DELAY = 0.4
   private static let OUTLINE_WIDTH = 240.0
   private static let SIDE_WIDTH = 320.0
   private static let PROBLEMS_HEIGHT = 150.0
   private static let SEVERITY_WIDTH = 70.0
   private static let PLACE_WIDTH = 180.0
   private static let SOURCES = "sources"
   private static let ENDING = "cscript"
   private static let BATTLE = "battle"

   /// The open battle data, or nil: scripts are checked against it with its unsaved changes, and it follows renames.
   var open_battle: () -> BattleProject? = { nil }

   /// The engine inside the application, for games without one of their own.
   private let shipped_engine: String?

   private(set) var project: ScriptProject?
   private(set) var surroundings: ScriptSurroundings?
   private(set) var check: ScriptCheck?
   private var words: ScriptWords?
   private var colors: ScriptColors?
   private var waiting: WaitingWork?

   /// The source shown, and the outline's picked entry.
   private var source: String?
   private var picked: String?
   private var side = Key.SETTINGS
   private var target: CodeField.Target?
   private var insertion: CodeField.Insertion?
   private lazy var settings = ScriptSettingsPanel(self)
   private lazy var placeholders = PlaceholdersPanel(self)

   public init(shipped_engine: String? = nil)
   {
      self.shipped_engine = shipped_engine
      super.init()

      for panel in [settings, placeholders] as [Panel]
      {
         panel.on_status = { [weak self] in self?.say($0) }
      }
   }

   public override var id: String { "scripts" }
   public override var title: String { "Scripts" }
   public override var file_key: String { "scripts" }
   public override var inner_panels: [Panel] { [settings, placeholders] }
   public override var dirty: Bool { project?.dirty == true }
   public override var undo_label: String? { project?.undo_label }
   public override var redo_label: String? { project?.redo_label }

   // -- files --------------------------------------------------------------------------------------------------------

   public override func open_file(_ path: String) throws { try show(ScriptProject.open(path)) }

   public override func close_file()
   {
      waiting?.cancel()
      (waiting, project, surroundings, check, words, colors) = (nil, nil, nil, nil, nil, nil)
      (source, picked, target, insertion) = (nil, nil, nil, nil)
   }

   private func show(_ opened: ScriptProject) throws
   {
      let engine = try EngineFolder.find(for: opened.path, shipped: shipped_engine)
      let read = try surroundings(of: opened, engine: engine)
      let found = ScriptWords(read.language)
      words = found
      colors = ScriptColors(found, read.language)
      surroundings = read
      project = opened
      source = opened.sources.first
      check_sources()
   }

   public override func save() throws
   {
      try project?.save()
      refresh()
   }

   private func save_source()
   {
      attempt("Save")
      {
         if let source
         {
            try project?.save(source)
            say("Saved \(source)")
         }
      }
   }

   /// The manifests the scripts name may have changed on another page.
   public override func appear()
   {
      if project != nil
      {
         attempt("Scripts") { try read_again() }
      }
   }

   private func read_again() throws
   {
      if let project
      {
         let engine = try EngineFolder.find(for: project.path, shipped: shipped_engine)
         surroundings = try surroundings(of: project, engine: engine)
         check_sources()
      }
   }

   private func surroundings(of project: ScriptProject, engine: String) throws -> ScriptSurroundings
   {
      return try ScriptSurroundings(project.manifest, at: project.path, engine: engine,
                                    battle_sources: {
                                       [weak self] in self?.open_battle()?.sources() ?? ManifestSources() })
   }

   /// The sources as they are here, for a rename in the battle data that they follow.
   var open_sources: OpenScripts
   {
      return OpenScripts(
         text: { [weak self] path in
            self?.project.flatMap { project in project.source(at: path).flatMap { project.texts[$0] } }
         },
         change: { [weak self] path, text, label in
            guard let project = self?.project, let source = project.source(at: path) else
            {
               return
            }

            // Texts alone can't be refused.
            try? project.change(source, to: text, label)
            self?.check_sources()
            self?.refresh()
         })
   }

   private func new_scripts()
   {
      guard let path = host.save_file(FileQuestion("New scripts manifest", ["json"], name: "scripts.json")) else
      {
         return
      }

      attempt("New scripts")
      {
         _ = try ScriptProject.create(path)
         try open(path)
      }
   }

   private func open_scripts()
   {
      if let path = host.open_file(FileQuestion("Open scripts", ["json"]))
      {
         attempt("Open scripts") { try open(path) }
      }
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   public override func undo() { step { project?.undo() } }
   public override func redo() { step { project?.redo() } }

   private func step(_ work: () -> Void)
   {
      work()

      // The source shown may just have left the project.
      source = source.flatMap { project?.sources.contains($0) == true ? $0 : nil } ?? project?.sources.first
      check_sources()
      refresh()
   }

   private func type(_ text: String, in source: String)
   {
      project?.type(text, in: source)
      waiting?.cancel()
      waiting = host.later(ScriptsPage.CHECK_DELAY)
      { [weak self] in
         self?.project?.end_typing()
         self?.check_sources()
         self?.refresh()
      }
      refresh()
   }

   /// Checks the sources as they are in the editor.
   func check_sources()
   {
      waiting?.cancel()

      if let project
      {
         check = surroundings?.check(project.manifest, project.texts)
      }

      if let check
      {
         say((check.compiles ? "Compiles: " : "Does not compile: ") + check.summary)
      }
   }

   /// Runs a change of the project, checks the sources again and shows them. A refusal is told under a title.
   /// - Parameter reads_again: whether the manifest names other files afterwards.
   @discardableResult
   func change(_ title: String, reads_again: Bool = false, _ work: (ScriptProject, ScriptSurroundings) throws -> Void)
      -> Bool
   {
      guard let project, let surroundings else
      {
         return false
      }

      return attempt(title)
      {
         try work(project, surroundings)

         if reads_again
         {
            try read_again()
         }
         else
         {
            check_sources()
         }
      }
   }

   private func declare()
   {
      guard let project, let surroundings, let check, let first = project.sources.first else
      {
         return
      }

      var wanted = ScriptProject.Declaration()
      wanted.source = source ?? first
      wanted.lifetime = surroundings.language.lifetimes[0]
      let form = DeclarationForm(wanted, project, surroundings.language)

      if host.show_form("Declare a flag or variable", form, action: "Declare")
      {
         change("Declare") { project, surroundings in
            let line = try project.declare(form.wanted, surroundings.language, check.outline)
            say("\(form.wanted.source): \(line)")
         }
      }
   }

   private func rename()
   {
      guard let check, project != nil else
      {
         return
      }

      let named = picked.flatMap { entry in check.outline.items.values.joined().first { ScriptsPage.entry($0) == entry } }

      guard let old = named?.name ?? host.ask_text("Rename", "Name to rename:", start: ""),
            let new = host.ask_text("Rename", "New name for \(old):", start: old), new != old else
      {
         return
      }

      var said = ""
      let is_done = change("Rename") { project, surroundings in
         let count = try project.rename(old, to: new, surroundings.language, check.outline)

         do
         {
            let followed = try follow_in_battle(check.outline.find(old)?.kind, old, to: new)
            picked = nil
            said = "Renamed \(old) to \(new) in \(count + followed.count) place(s)" +
                   (followed.isEmpty ? "" : ", \(followed.count) of them in the battle data")
         }
         catch
         {
            project.undo()
            throw error
         }
      }

      // After the check, whose words would take its place.
      if is_done
      {
         say(said)
      }
   }

   /// Follows a rename into the battle data the scripts manifest names, which has names of scripts, flags and variables
   /// too: into the open one as an undo step of its own, else into its files.
   private func follow_in_battle(_ kind: ScriptOutline.Kind?, _ old: String, to new: String) throws -> [String]
   {
      guard let project, let kind, let relative = project.manifest.text(ScriptsPage.BATTLE) else
      {
         return []
      }

      let path = Files.join(Files.folder(of: project.path), relative)

      if let open = open_battle(), Files.real_path(open.battle.path) == Files.real_path(path)
      {
         return try FieldReferences.follow_game_rename(open, kind: kind.rawValue, old, to: new)
      }

      return Files.is_file(path) ? try FieldReferences.follow_game_rename(path, kind: kind.rawValue, old, to: new) : []
   }

   private func add_source()
   {
      guard let project else
      {
         return
      }

      let folder = Files.folder(of: project.path)

      if let path = host.save_file(FileQuestion("Add a source", [ScriptsPage.ENDING], folder: folder,
                                                name: "new.\(ScriptsPage.ENDING)"))
      {
         change("Add source") { project, _ in
            let added = Files.relative(path, to: folder)
            try project.add_source(added)
            source = added
         }
      }
   }

   private func remove_source()
   {
      if let source, host.confirm("Remove source", "Take \(source) out of the scripts? The file stays on the disk.",
                                  action: "Remove")
      {
         change("Remove source") { project, _ in
            try project.remove_source(source)
            self.source = project.sources.first
         }
      }
   }

   private func insert(_ text: String)
   {
      insertion = CodeField.Insertion(number: (insertion?.number ?? 0) + 1, text: text)
      refresh()
   }

   /// Shows a source at a place.
   private func go_to(_ file: String, line: Int, column: Int = 1)
   {
      if project?.sources.contains(file) == true
      {
         source = file
         target = CodeField.Target(number: (target?.number ?? 0) + 1, line: max(line, 1), column: max(column, 1))
         refresh()
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   public override var menus: [PageMenu]
   {
      let is_open = project != nil
      let can_edit = source.map { project?.unreadable.contains($0) == false } == true
      let templates = ScriptWords.TEMPLATES.map { word, text in MenuEntry(word) { [weak self] in self?.insert(text) } }
      return [PageMenu("Script",
      [
         MenuEntry("Check", enabled: is_open, shortcut: "k") { [weak self] in self?.appear() },
         MenuEntry("Save This Source", enabled: source.map { project?.is_changed($0) == true } == true)
         {
            [weak self] in self?.save_source()
         },
         MenuEntry(),
         MenuEntry("Declare Flag or Variable...", enabled: is_open, shortcut: "D") { [weak self] in self?.declare() },
         MenuEntry("Rename...", enabled: is_open, shortcut: "R") { [weak self] in self?.rename() },
         MenuEntry("Insert Statement", enabled: can_edit, entries: templates),
         MenuEntry(),
         MenuEntry("Add Source...", enabled: is_open) { [weak self] in self?.add_source() },
         MenuEntry("Remove This Source...", enabled: source != nil) { [weak self] in self?.remove_source() }
      ])]
   }

   public override func view() -> Node
   {
      guard let project, let check else
      {
         return .column(.label("This game has no scripts open", .heading),
                        .label("Scripts say what happens in a game: what people say, what doors do, which flags are " +
                               "set."),
                        .row(.button("Open scripts...") { [weak self] in self?.open_scripts() },
                             .button("New scripts...") { [weak self] in self?.new_scripts() }))
      }

      let sides = Tabs([Tabs.Tab(Key.SETTINGS, "Settings"), Tabs.Tab(Key.PLACEHOLDERS, "Placeholders")], selected: side,
                       content: Node(.embedded(side == Key.SETTINGS ? settings : placeholders)).with(key: side))
      { [weak self] in
         self?.side = $0
         self?.refresh()
      }

      return .split(is_horizontal: true,
                    outline(project, check).with(width: ScriptsPage.OUTLINE_WIDTH),
                    .split(is_horizontal: false, sources(project, check).with(fills: true),
                           problems(check).with(height: ScriptsPage.PROBLEMS_HEIGHT)).with(fills: true),
                    Node(.tabs(sides)).with(width: ScriptsPage.SIDE_WIDTH))
   }

   private static func entry(_ item: ScriptOutline.Item) -> String { "\(item.name)@\(item.file):\(item.line)" }

   private func outline(_ project: ScriptProject, _ check: ScriptCheck) -> Node
   {
      let files = project.sources.map {
         ListEntry("\(ScriptsPage.SOURCES)/\($0)", Files.name(of: $0) + (project.is_changed($0) ? " *" : ""), tip: $0)
      }
      let groups = ScriptOutline.Kind.DECLARED.map { kind in
         let items = check.outline.items[kind] ?? []
         return ListEntry(kind.rawValue, kind.heading, detail: String(items.count),
                          starts_open: [.script, .flag, .variable].contains(kind), entries: items.map {
            ListEntry(ScriptsPage.entry($0), $0.name, detail: $0.detail, tip: "\($0.file):\($0.line)")
         })
      }
      let top = ListEntry(ScriptsPage.SOURCES, "Sources", detail: String(files.count), entries: files)

      return Node(.list(EntryList([top] + groups, selected: picked, activate: { [weak self] in self?.open_entry($0) })
      { [weak self] in
         self?.picked = $0
         self?.refresh()
      })).with(key: Key.OUTLINE)
   }

   private func open_entry(_ entry: String)
   {
      if let file = project?.sources.first(where: { "\(ScriptsPage.SOURCES)/\($0)" == entry })
      {
         go_to(file, line: 1)
      }
      else if let item = check?.outline.items.values.joined().first(where: { ScriptsPage.entry($0) == entry })
      {
         go_to(item.file, line: item.line)
      }
   }

   private func sources(_ project: ScriptProject, _ check: ScriptCheck) -> Node
   {
      guard let source else
      {
         return .column(.label("These scripts have no sources yet."),
                        .row(.button("Add source...") { [weak self] in self?.add_source() }))
      }

      let is_unreadable = project.unreadable.contains(source)
      var code = CodeField(text: project.texts[source] ?? "", color: { [weak self] in self?.colors?.spans($0) ?? [] })
      { [weak self] in
         self?.type($0, in: source)
      }
      code.is_read_only = is_unreadable
      code.placeholder = is_unreadable ? "\(source) is not UTF-8 text: convert it to UTF-8 to edit it here" : ""
      code.target = target
      code.insertion = insertion
      code.marks = check.diagnostics.filter { $0.file == source && $0.line > 0 }.map {
         CodeField.Mark(line: $0.line, column: $0.column, is_error: $0.is_error, message: $0.reason)
      }
      code.complete = { [weak self] in self?.words?.completions($0, self?.check?.names ?? [:]) ?? [] }
      code.help = { [weak self] in self?.words?.help($1, after: $0) }

      let tabs = project.sources.map {
         Tabs.Tab($0, Files.name(of: $0) + (project.is_changed($0) ? " *" : ""))
      }
      return Node(.tabs(Tabs(tabs, selected: source, content: Node(.code(code)).with(key: Key.SOURCE + source, fills: true))
      { [weak self] in
         self?.source = $0
         self?.refresh()
      }))
   }

   private func problems(_ check: ScriptCheck) -> Node
   {
      let manifest = Files.name(of: project?.path ?? "")
      let rows = check.diagnostics.map { problem in
         [DataTable.Cell(problem.is_error ? "error" : "warning", problem.is_error ? .error : .warning),
          DataTable.Cell((problem.file.isEmpty ? manifest : problem.file) + (problem.line > 0 ? ":\(problem.line)" : "")),
          DataTable.Cell(problem.reason)]
      }
      let columns = [DataTable.Column("", width: ScriptsPage.SEVERITY_WIDTH),
                     DataTable.Column("Where", width: ScriptsPage.PLACE_WIDTH), DataTable.Column("Problem")]

      return Node(.table(DataTable(columns, rows, activate: { [weak self] row in
         let problem = check.diagnostics[row]
         self?.go_to(problem.file, line: problem.line, column: problem.column)
      }))).with(key: Key.PROBLEMS)
   }

   /// The buttons of the settings tab that work on the sources.
   var tools: Node
   {
      return .column(
         .button("Declare flag or variable...") { [weak self] in self?.declare() }
            .with(tip: "Add a declaration to a source"),
         .button("Rename...") { [weak self] in self?.rename() }
            .with(tip: "Rename the declaration picked in the outline everywhere"),
         .button("Add source...") { [weak self] in self?.add_source() }.with(tip: "Add a script file to the manifest"))
   }
}
