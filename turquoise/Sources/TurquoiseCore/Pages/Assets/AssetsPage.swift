/// The Assets page: the pictures, animations, texts and screens an asset manifest holds or names, each kind on a tab.
public final class AssetsPage: StudioPage
{
   /// The ids of the page's tabs.
   public enum Part
   {
      public static let ANIMATION = "animation"
      public static let ANIMATION_SCRIPTS = "animation scripts"
      public static let AFFINE = "affine animations"
      public static let SCANLINE = "scanline effects"
      public static let SCENES = "scenes"
      public static let EXTENSIONS = "extensions"
      public static let DOORS = "doors"
      public static let TEXT = "text"
      public static let CREDITS = "credits"
      public static let TEXT_TABLES = "text tables"
      public static let FONTS = "fonts"
      public static let TEXT_BOXES = "text boxes"
      public static let MENUS = "menu styles"
      public static let SCREEN_GRAPHICS = "screen graphics"
      public static let SCREEN_PLANS = "screen plans"
      public static let MANIFEST = "manifest"
   }

   /// A tab.
   private typealias Page = (id: String, title: String, panel: AssetPanel)

   /// Seconds after the last change before the assets are compiled again.
   private static let CHECK_DELAY = 0.25
   private static let FILE_ENDINGS = ["json"]
   private static let FILE_NAME = "assets.json"

   /// The engine inside the application, for games without one of their own.
   private let shipped_engine: String?

   private(set) var workspace: AssetWorkspace?

   /// The tab in front.
   public private(set) var part = Part.ANIMATION

   private var pages: [Page] = []
   private var waiting: WaitingWork?

   /// A file of another kind that is looked at, or nil.
   private var data_view: DataViewPanel?

   public init(shipped_engine: String? = nil)
   {
      self.shipped_engine = shipped_engine
      super.init()
   }

   public override var id: String { "assets" }
   public override var title: String { "Assets" }
   public override var file_key: String { "assets" }
   public override var inner_panels: [Panel] { pages.map(\.panel) + [data_view].compactMap { $0 } }

   /// The tab in front, or nil without a manifest.
   private var panel: AssetPanel? { pages.first { $0.id == part }?.panel }

   /// Every document of the page, the manifest first.
   private var documents: [Document]
   {
      let manifest = workspace?.project.document
      return ([manifest].compactMap { $0 } + (workspace?.documents ?? []) + pages.flatMap(\.panel.own_documents))
         .reduce(into: []) { found, next in found += found.contains { $0 === next } ? [] : [next] }
   }

   public override var dirty: Bool { documents.contains(where: \.dirty) }
   public override var unsaved: [Document] { documents.filter(\.dirty) }

   public override func document(at path: String) -> Document?
   {
      let place = Files.real_path(path)
      return documents.first { Files.real_path($0.path) == place }
   }

   public override var undo_label: String? { panel?.document.undo_label }
   public override var redo_label: String? { panel?.document.redo_label }

   // -- files --------------------------------------------------------------------------------------------------------

   public override func open_file(_ path: String) throws { try show(AssetProject.open(path, shipped: shipped_engine)) }

   public override func close_file()
   {
      waiting?.cancel()
      panel?.leave()
      (workspace, pages, waiting, data_view) = (nil, [], nil, nil)
   }

   private func show(_ project: AssetProject) throws
   {
      let opened = try AssetWorkspace(project)
      workspace = opened
      pages = [(Part.ANIMATION, "Animation", AnimationPanel(opened)),
               (Part.ANIMATION_SCRIPTS, "Animation scripts", AnimationScriptsPanel(opened)),
               (Part.AFFINE, "Affine animations", AffinePanel(opened)),
               (Part.SCANLINE, "Scanline effects", ScanlinePanel(opened)),
               (Part.SCENES, "Scenes", ScenesPanel(opened)),
               (Part.EXTENSIONS, "Machine extensions", ExtensionsPanel(opened)),
               (Part.DOORS, "Doors", DoorsPanel(opened)),
               (Part.TEXT, "Text", TextsPanel(opened)),
               (Part.CREDITS, "Credits", CreditsPanel(opened)),
               (Part.TEXT_TABLES, "Text tables", TextTablesPanel(opened)),
               (Part.FONTS, "Fonts", FontsPanel(opened)),
               (Part.TEXT_BOXES, "Text boxes", TextBoxesPanel(opened)),
               (Part.MENUS, "Menu styles", MenusPanel(opened)),
               (Part.SCREEN_GRAPHICS, "Screen graphics", ScreenGraphicsPanel(opened)),
               (Part.SCREEN_PLANS, "Screen plans", PlansPanel(opened)),
               (Part.MANIFEST, "Manifest", ManifestPanel(opened))]

      for panel in pages.map(\.panel)
      {
         panel.host = host
         panel.on_status = { [weak self] in self?.say($0) }
         panel.on_edit = { [weak self] in self?.changed() }
      }

      project.document.listen { [weak self, weak opened] in
         if self?.workspace === opened
         {
            self?.check_later()
         }
      }

      if let problem = opened.settings_problem
      {
         say("The game's text settings can't be read: \(problem)")
      }
   }

   /// Compiles the assets once the user pauses.
   private func check_later()
   {
      waiting?.cancel()
      waiting = host.later(AssetsPage.CHECK_DELAY)
      { [weak self] in
         self?.workspace?.validate()
         self?.refresh()
      }
   }

   private func changed() { refresh() }

   private func finish_typing() { pages.forEach { $0.panel.finish_typing() } }

   public override func save() throws
   {
      finish_typing()

      for document in documents where document.dirty
      {
         try document.save()
      }

      refresh()
   }

   /// Whether the open files may be closed: unsaved changes are asked about first.
   private func may_close() -> Bool
   {
      finish_typing()

      guard dirty else
      {
         return true
      }

      switch host.ask_to_save("Save the changes to the assets first?")
      {
         case .save:
            return attempt("Save") { try save() }

         case .discard:
            return true

         case .cancel:
            return false
      }
   }

   private func new_manifest()
   {
      guard may_close(), let path = host.save_file(FileQuestion("New asset manifest", AssetsPage.FILE_ENDINGS,
                                                                name: AssetsPage.FILE_NAME)) else
      {
         return
      }

      attempt("New asset manifest")
      {
         try JsonText.save(path, .object(JsonObject([("schema", .string(AssetCompiler.SCHEMA)), ("id", "untitled"),
                                                     ("assets", [])])))
         try open(path)
      }
   }

   private func open_manifest()
   {
      guard let path = host.open_file(FileQuestion("Open an asset manifest", AssetsPage.FILE_ENDINGS)) else
      {
         return
      }

      // A file of another kind is shown, not refused.
      if let file = try? DataView(path), file.schema != AssetCompiler.SCHEMA
      {
         look_at(file)
         say("\(Files.name(of: path)) is no asset manifest: shown read-only in the data view")
      }
      else if may_close()
      {
         attempt("Open an asset manifest") { try open(path) }
      }
   }

   private func open_data()
   {
      if let path = host.open_file(FileQuestion("Open data file (read-only)", AssetsPage.FILE_ENDINGS))
      {
         attempt("Open data file") { look_at(try DataView(path)) }
      }
   }

   private func look_at(_ file: DataView)
   {
      panel?.leave()
      let view = DataViewPanel(file)
      { [weak self] in
         self?.data_view = nil
         self?.refresh()
      }

      view.host = host
      data_view = view
      refresh()
   }

   /// Saves everything, the manifest under a new name; its images go beside it.
   private func save_as()
   {
      guard let project = workspace?.project,
            let path = host.save_file(FileQuestion("Save the asset manifest as", AssetsPage.FILE_ENDINGS,
                                                   folder: project.folder,
                                                   name: Files.name(of: project.document.path))) else
      {
         return
      }

      attempt("Save as")
      {
         finish_typing()
         try documents.filter { $0.dirty && $0 !== project.document }.forEach { try $0.save() }
         project.document.move(to: path)
         try project.document.save()

         // Paths count from the new folder, and the game may be another one.
         panel?.leave()
         let engine = try EngineFolder.find(for: path, shipped: shipped_engine)
         let page = try AssetProject.game_page(for: path, engine: engine)
         try show(AssetProject(project.document, engine: engine, page: page))
         move(to: path)
         say("Saved \(path)")
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   public override var menus: [PageMenu]
   {
      let is_open = workspace != nil

      return [PageMenu("Assets",
      [
         MenuEntry("New Asset Manifest…") { [weak self] in self?.new_manifest() },
         MenuEntry("Open Asset Manifest…") { [weak self] in self?.open_manifest() },
         MenuEntry("Save Asset Manifest As…", enabled: is_open) { [weak self] in self?.save_as() },
         MenuEntry(),
         MenuEntry("Open Data File (Read-Only)…") { [weak self] in self?.open_data() },
      ])]
   }

   public override func undo() { step { $0.undo() } }
   public override func redo() { step { $0.redo() } }

   private func step(_ take: (Document) -> Void)
   {
      finish_typing()
      panel.map { take($0.document) }
      refresh()
   }

   private func show(_ next: String)
   {
      panel?.leave()
      part = next
      panel?.appear()
      refresh()
   }

   public override var parts: [PagePart] { data_view == nil ? pages.map { PagePart($0.id, $0.title) } : [] }
   public override var front_part: String? { panel == nil || data_view != nil ? nil : part }
   public override func show_part(_ id: String) { show(id) }

   public override func view() -> Node
   {
      if let data_view
      {
         return Node(.embedded(data_view)).with(key: "data view", fills: true)
      }

      guard let workspace, let panel else
      {
         return .column(.label("This game has no assets yet", .heading),
                        .label("An asset manifest holds the game's sprites, texts, doors and screens."),
                        .row(.button("New…", is_primary: true) { [weak self] in self?.new_manifest() },
                             .button("Open…") { [weak self] in self?.open_manifest() }))
      }

      let tabs = Tabs(pages.map { Tabs.Tab($0.id, $0.title) }, selected: part,
                      content: Node(.embedded(panel)).with(key: part, fills: true)) { [weak self] in self?.show($0) }

      return .column([Node(.tabs(tabs)).with(fills: true), .label(workspace.summary, .muted)] +
                     workspace.problems.map { .label($0, .error) }).with(fills: true)
   }
}
