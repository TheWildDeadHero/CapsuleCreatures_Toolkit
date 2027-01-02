/// The Project page: how the game is built, its code page, what its overworld does each frame, and what
/// its saves hold.
public final class ProjectPage: StudioPage
{
   /// The ids of its tabs.
   public enum Part
   {
      public static let SETTINGS = "build settings"
      public static let MEMORY = "gba memory"
      public static let USAGE = "build usage"
      public static let CODE_PAGE = "code page"
      public static let FIELD = "field frame"
      public static let SAVES = "save shapes"
   }

   private typealias Page = (id: String, title: String, panel: ProjectPanel)

   private let shipped_engine: String?
   private let shipped_toolkit: String?
   private let settings: UserSettings

   /// The documents the pages share.
   private let workspace: Workspace

   private(set) var game: OpenProject?
   private var pages: [Page] = []
   private(set) var part = Part.SETTINGS

   /// - Parameter shipped_engine: the engine folder inside the application, or nil.
   /// - Parameter shipped_toolkit: the toolkit folder inside the application, or nil.
   public init(shipped_engine: String? = nil, shipped_toolkit: String? = nil, settings: UserSettings = UserSettings(),
               workspace: Workspace = Workspace())
   {
      self.shipped_engine = shipped_engine
      self.shipped_toolkit = shipped_toolkit
      self.settings = settings
      self.workspace = workspace
      super.init()
   }

   public override var id: String { "project" }
   public override var title: String { "Project" }
   public override var file_key: String { "project" }
   public override var inner_panels: [Panel] { pages.map(\.panel) }

   /// The tab in front's panel.
   private var panel: ProjectPanel? { pages.first { $0.id == part }?.panel }

   /// The name of the open game as it is edited, or nil.
   public var game_name: String?
   {
      guard let game else
      {
         return nil
      }

      let name = game.document.data.text("name") ?? ""
      return name.isEmpty ? Files.name(of: game.folder) : name
   }

   private var documents: [Document]
   {
      var found = [game?.document].compactMap { $0 }

      for document in pages.compactMap(\.panel.document) where !found.contains(where: { $0 === document })
      {
         found.append(document)
      }

      return found
   }

   public override var dirty: Bool { documents.contains(where: \.dirty) }
   public override var undo_label: String? { panel?.document?.undo_label }
   public override var redo_label: String? { panel?.document?.redo_label }

   // -- files --------------------------------------------------------------------------------------------------------

   public override func open_file(_ path: String) throws
   {
      let document = try workspace.open(path, schema: GameFile.PROJECT_SCHEMA, for: self)
      let opened = OpenProject(document, engine: try EngineFolder.find(for: path, shipped: shipped_engine),
                               toolkit: ToolkitFolder.find(shipped: shipped_toolkit), settings: settings)
      game = opened
      pages = [(Part.SETTINGS, "Build settings", BuildSettingsPanel(opened)),
               (Part.MEMORY, "GBA memory", GbaMemoryPanel(opened)),
               (Part.USAGE, "Build usage", BuildUsagePanel(opened)),
               (Part.CODE_PAGE, "Code page", CodePagePanel(opened)),
               (Part.FIELD, "Field frame", FieldFramePanel(opened)),
               (Part.SAVES, "Save shapes", SaveShapesPanel(opened))]

      for panel in pages.map(\.panel)
      {
         panel.host = host
         panel.on_status = { [weak self] in self?.say($0) }
         panel.on_change = { [weak self] in self?.refresh() }
         panel.appear()
      }
   }

   public override func close_file()
   {
      (game, pages, part) = (nil, [], Part.SETTINGS)
      workspace.release(self)
   }

   /// Other pages may have changed the game's files.
   public override func appear()
   {
      panel?.appear()
      refresh()
   }

   public override func save() throws
   {
      let changed = documents.filter(\.dirty)
      try changed.forEach { try $0.save() }
      refresh()

      if !changed.isEmpty
      {
         say("Saved " + changed.map { Files.name(of: $0.path) }.joined(separator: ", "))
      }
   }

   public override func undo() { step { $0.undo() } }

   public override func redo() { step { $0.redo() } }

   private func step(_ take: (Document) -> Bool)
   {
      if let document = panel?.document, take(document)
      {
         panel?.appear()
         refresh()
      }
   }

   /// Brings a tab to the front.
   public func show(_ next: String)
   {
      part = next
      appear()
   }

   public override var parts: [PagePart] { pages.map { PagePart($0.id, $0.title) } }
   public override var front_part: String? { panel == nil ? nil : part }
   public override func show_part(_ id: String) { show(id) }

   public override func view() -> Node
   {
      guard let panel else
      {
         return .column(.label("No game is open", .heading),
                        .label("Open a game's reference/project.json to edit how it is built."))
      }

      return Node(.tabs(Tabs(pages.map { Tabs.Tab($0.id, $0.title) }, selected: part, content: panel.view())
      { [weak self] in
         self?.show($0)
      })).with(fills: true)
   }
}
