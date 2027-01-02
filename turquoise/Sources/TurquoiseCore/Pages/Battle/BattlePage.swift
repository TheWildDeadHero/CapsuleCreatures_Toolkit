/// The Battle page: a game's battle data. A navigator groups its pages by the file they edit: the content, the
/// structure and the logic.
public final class BattlePage: StudioPage
{
   /// The keys of the page's controls.
   public enum Key
   {
      public static let PAGES = PageTour.PAGES
   }

   /// The page for effect logic, which other pages open.
   static let EFFECTS = "effects"

   private static let NAVIGATOR_WIDTH = 220.0
   private static let COMPILES = "battle data compiles"
   private static let FILE_ENDINGS = ["json"]

   /// How much of a problem the line below the page shows; the rest is in its tip.
   private static let PROBLEM_LENGTH = 120

   /// The battle data, or nil while none is open.
   public private(set) var project: BattleProject?

   /// What renames in the battle data are followed by besides its own references, such as the plugins' data.
   public var rename_hooks: [BattleProject.RenameHook] = []
   {
      didSet { project?.rename_hooks = rename_hooks }
   }

   /// The documents the other pages have open, and the game's scripts as the Scripts page has them:
   /// renames follow there.
   weak var neighbours: PluginStore?
   var open_scripts: OpenScripts?

   /// Asks for new battle data made from a template, and opens it here.
   var make_battle_data: () -> Void = {}

   /// Shows the game's code page.
   public var show_code_page: () -> Void = {}

   /// The engine inside the application, for a game without one of its own.
   public var shipped_engine: String?

   private var pages: [BattlePanel] = []
   private(set) var shown: BattlePanel?

   public override var id: String { "battle" }
   public override var title: String { "Battle" }
   public override var file_key: String { "battle" }
   public override var inner_panels: [Panel] { pages }

   public override var dirty: Bool { project?.dirty == true }
   public override var unsaved: [Document] { project?.edited_documents.filter(\.dirty) ?? [] }
   public override var undo_label: String? { edited?.undo_label }
   public override var redo_label: String? { edited?.redo_label }

   /// The document the page in front changes.
   private var edited: Document? { shown.flatMap { $0.is_editing ? $0.document : nil } }

   public override func document(at path: String) -> Document?
   {
      let place = Files.real_path(path)
      return project?.edited_documents.first { Files.real_path($0.path) == place }
   }

   // -- files --------------------------------------------------------------------------------------------------------

   public override func open_file(_ path: String) throws
   {
      let keys = try BattleSplit.inline_keys(path)

      if !keys.isEmpty
      {
         let (target, name) = (Files.name(of: BattleSplit.target(of: path)), Files.name(of: path))
         let question = "\(name) is single-file battle data. Split it into \(name) and \(target)? Both files are " +
                        "written now."

         if host.confirm("Split the battle data", question, action: "Split")
         {
            try BattleSplit.split(path)
         }
      }

      try show(BattleProject.open(path))
      offer_migration()
   }

   public override func close_file()
   {
      shown?.leave()
      (project, shown, pages) = (nil, nil, [])
   }

   /// Stops what the pages have running beside the window.
   public func stop() { pages.forEach { $0.stop() } }

   private func show(_ opened: BattleProject) throws
   {
      let kept = shown?.id
      opened.rename_hooks = rename_hooks
      opened.neighbours = neighbours
      opened.open_scripts = open_scripts
      project = opened
      pages = (BattlePage.CONTENT_PAGES + BattlePage.STRUCTURE_PAGES + BattlePage.LOGIC_PAGES).map { $0.init(opened) }
      shown = pages.first { $0.id == kept } ?? pages.first

      for page in pages
      {
         page.host = host
         page.on_status = { [weak self] in self?.say($0) }
         page.on_edit = { [weak self] in self?.refresh() }
         page.on_show = { [weak self] in self?.show_page($0, entry: $1) ?? false }

         if let link = page as? CodePageLinkPanel
         {
            link.shipped_engine = shipped_engine
            link.open_code_page = { [weak self] in self?.show_code_page() }
         }
      }
   }

   public override func save() throws
   {
      shown?.leave()
      try project?.save_all()
      refresh()
   }

   /// Saves the file the page in front edits, and the ones its steps changed with it: a rename is never saved in part.
   private func save_page()
   {
      shown?.leave()

      guard let shown else
      {
         return
      }

      attempt("Save")
      {
         let changed = EditGroup.saved_together(with: shown.document).filter(\.dirty)
         try changed.forEach { try $0.save() }
         let names = changed.isEmpty ? [shown.document] : changed
         say("Saved \(names.map { Files.name(of: $0.path) }.joined(separator: ", "))")
      }
   }

   /// Asks about unsaved changes of the battle data, before other data takes its place.
   /// - Returns: whether to go on.
   func settle_changes() -> Bool
   {
      shown?.leave()

      guard dirty else
      {
         return true
      }

      switch host.ask_to_save("Save the changes to the battle data?")
      {
         case .save: return attempt("Save") { try save() }
         case .discard: return true
         case .cancel: return false
      }
   }

   private func choose_data()
   {
      if settle_changes(), let path = host.open_file(FileQuestion("Open battle data", BattlePage.FILE_ENDINGS))
      {
         open_data(path)
      }
   }

   /// Opens battle data in place of what is open, which stays when the other does not open.
   @discardableResult
   func open_data(_ path: String) -> Bool
   {
      return attempt("Open battle data")
      {
         // Data in one file is split by `open`, which asks first.
         if try BattleSplit.inline_keys(path).isEmpty
         {
            _ = try BattleProject.open(path)
         }

         try open(path)
      }
   }

   private func offer_migration()
   {
      let question = "This battle data describes its stages and chart in an older form, which the pages can't edit. " +
                     "Bring it to the current form? It is one undo step; nothing is written until you save."

      if let project, OlderStructure.needs_migration(project), host.confirm("Older battle data", question,
                                                                           action: "Convert")
      {
         migrate()
      }
   }

   private func migrate()
   {
      attempt("Convert stages and chart")
      {
         let done = try project?.edit("Convert stages and chart") { [project] in
            project.map(OlderStructure.migrate) ?? []
         } ?? []
         say(done.isEmpty ? "The stages and the chart are in the current form already" : done.joined(separator: "; "))
      }
   }

   private func check()
   {
      let problems = project?.target_problems() ?? []
      host.tell("Check", problems.isEmpty ? "The battle data compiles for every platform the game builds for."
                                          : problems.joined(separator: "\n"))
   }

   // -- pages --------------------------------------------------------------------------------------------------------

   /// Brings a page of the navigator to the front and lets it pick an entry; says whether it could.
   @discardableResult
   public func show_page(_ id: String, entry: String? = nil) -> Bool
   {
      guard let next = pages.first(where: { $0.id == id }) else
      {
         return false
      }

      if next !== shown
      {
         shown?.leave()
         shown = next
         next.appear()
      }

      let is_picked = entry.map(next.pick) ?? true
      refresh()
      return is_picked
   }

   /// Brings the first page of a group to the front.
   @discardableResult
   func show_group(_ group: BattleGroup) -> Bool
   {
      return pages.first { $0.group == group }.map { show_page($0.id) } ?? false
   }

   /// Files of other pages may have changed.
   public override func appear() { shown?.appear() }

   public override func disappear() { shown?.leave() }

   public override func undo() { step { $0.undo() } }
   public override func redo() { step { $0.redo() } }

   private func step(_ take: (Document) -> Void)
   {
      shown?.leave()
      edited.map(take)
      refresh()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   public override var menus: [PageMenu]
   {
      let is_open = project != nil

      return [PageMenu("Battle",
      [
         MenuEntry("New Battle Data…") { [weak self] in self?.make_battle_data() },
         MenuEntry("Open Battle Data…") { [weak self] in self?.choose_data() },
         MenuEntry("Save This Page's File", enabled: shown?.document.dirty == true) { [weak self] in
            self?.save_page()
         },
         MenuEntry(),
         MenuEntry("Check", enabled: is_open) { [weak self] in self?.check() },
         MenuEntry("Convert Older Stages and Chart", enabled: is_open) { [weak self] in self?.migrate() },
      ])]
   }

   public override var parts: [PagePart] { pages.map { PagePart($0.id, $0.title, group: $0.group.title) } }
   public override var front_part: String? { shown?.id }
   public override func show_part(_ id: String) { _ = show_page(id) }

   public override func view() -> Node
   {
      guard let project, let shown else
      {
         return .column(.label("No battle data", .heading),
                        .label("Open a game that has battle data, or start new battle data from the Battle menu.",
                               .muted))
      }

      return .column(
         .split(is_horizontal: true, navigator(project).with(width: BattlePage.NAVIGATOR_WIDTH),
                Node(.embedded(shown)).with(key: shown.id, fills: true)).with(fills: true),
         status(project))
   }

   private func navigator(_ project: BattleProject) -> Node
   {
      let groups = BattleGroup.allCases.map { group in
         let pages = self.pages.filter { $0.group == group }.map { page -> ListEntry in
            let is_usual = page.own_document === group.document(of: project)
            return ListEntry(page.id, page.title, detail: is_usual ? "" : BattlePage.name(page.own_document),
                             tip: "Edits \(Files.name(of: page.document.path))")
         }
         return ListEntry(group.rawValue, group.title, detail: BattlePage.name(group.document(of: project)),
                          style: .heading, entries: pages)
      }
      return Node(.list(EntryList(groups, selected: shown?.id) { [weak self] in _ = self?.show_page($0) }))
         .with(key: Key.PAGES)
   }

   private func status(_ project: BattleProject) -> Node
   {
      let problem = project.target_problems().joined(separator: "\n")
      let short = problem.count <= BattlePage.PROBLEM_LENGTH ? problem
                                                             : problem.prefix(BattlePage.PROBLEM_LENGTH) + "…"
      return .row(.label(edited.map { "Editing \(BattlePage.name($0))" } ?? "", .muted).with(fills: true),
                  .label(problem.isEmpty ? BattlePage.COMPILES : "compile error: \(short)",
                         problem.isEmpty ? .muted : .error)
                     .with(tip: problem.isEmpty ? nil : problem))
   }

   private static func name(_ document: Document) -> String
   {
      return Files.name(of: document.path) + (document.dirty ? " *" : "")
   }
}
