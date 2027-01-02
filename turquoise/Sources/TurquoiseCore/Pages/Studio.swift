import Foundation

/// The Studio without its window: the open game and its pages.
public final class Studio
{
   public let world: WorldPage
   public let scripts: ScriptsPage
   public let project: ProjectPage
   public let plugins: PluginsPage
   public let audio = AudioPage()
   public let battle = BattlePage()
   public let bestiary: BestiaryPage
   public let pages: [StudioPage]

   /// Builds the open game.
   public private(set) lazy var build = make_build()

   private let shipped_engine: String?
   private let shipped_toolkit: String?

   /// The page in front.
   public private(set) var page: StudioPage

   /// The opened file, or nil.
   public private(set) var file: String?

   /// What is remembered between sessions.
   public let settings: UserSettings

   /// The documents the pages share.
   public let workspace = Workspace()

   /// Called when anything the window shows may have changed.
   public var on_change: () -> Void = {}

   /// Called with a line for the status bar.
   public var on_status: (String) -> Void = { _ in }

   /// The game's name as its project manifest gives it, or its folder's; nil without a game.
   public var game_name: String? { project.file == nil ? nil : project.game_name }

   /// Whether the pages show although no game is open.
   public internal(set) var is_start_skipped = false

   /// What a window without a game shows, besides the pages.
   private lazy var start_page = StartPanel(self)

   /// What the window shows: the start page until a game is open.
   public var front: Panel { file == nil && !is_start_skipped ? start_page : page }

   /// The places the user was at, for the Mac view.
   var trail = Trail()

   /// The window the pages ask.
   public var host: PanelHost = SilentHost()
   {
      didSet
      {
         pages.forEach { $0.host = host }
         start_page.host = host
         build.host = host
      }
   }

   /// - Parameter shipped_engine: the engine folder inside the application, or nil.
   /// - Parameter shipped_toolkit: the toolkit folder inside the application, or nil.
   public init(shipped_engine: String? = nil, shipped_toolkit: String? = nil, settings: UserSettings = UserSettings())
   {
      self.settings = settings
      self.shipped_engine = shipped_engine
      self.shipped_toolkit = shipped_toolkit
      world = WorldPage(shipped_engine: shipped_engine)
      project = ProjectPage(shipped_engine: shipped_engine, shipped_toolkit: shipped_toolkit, settings: settings,
                            workspace: workspace)
      plugins = PluginsPage(shipped_engine: shipped_engine, shipped_toolkit: shipped_toolkit, workspace: workspace)
      bestiary = BestiaryPage(shipped_engine: shipped_engine, workspace: workspace)
      scripts = ScriptsPage(shipped_engine: shipped_engine)
      pages = [world, AssetsPage(shipped_engine: shipped_engine), scripts, battle, bestiary, audio, project, plugins]
      page = world
      battle.shipped_engine = shipped_engine

      for page in pages
      {
         page.on_change = { [weak self] in self?.on_change() }
         page.on_status = { [weak self] in self?.on_status($0) }
      }

      world.empty_view = { [weak self] in self?.view_without_world ?? .column() }
      world.world_entries = { [weak self] in self?.world_entries ?? [] }
      start_page.on_change = { [weak self] in self?.on_change() }
      connect_plugins()
      connect_bestiary()
      connect_battle()
   }

   /// What the Bestiary page needs of the other pages, and what it follows of theirs.
   private func connect_bestiary()
   {
      let page = bestiary
      page.other_pages = { [weak self, weak page] in self?.pages.filter { $0 !== page } ?? [] }
      page.game = { [weak self] in
         self.flatMap { $0.project.file ?? $0.world.file.flatMap { ProjectManifest.find(for: $0) } }
      }
      page.open_world = { [weak self] in self?.world.session?.world }
      page.plugins = { [weak self] in self?.plugins.plugins }
      world.rename_hooks.append { [weak page] in try page?.follow($0, $1, $2) }
   }

   /// The engine's folder: the open game's, or the one new games get. Nil when there is none.
   var engine: String?
   {
      let start = project.file ?? file ?? toolkit.map { Files.join($0, ToolkitFolder.PACKAGE) }
         ?? FileManager.default.currentDirectoryPath + "/."
      return try? EngineFolder.find(for: start, shipped: shipped_engine)
   }

   /// The folder with the toolkit's Python package, or nil when it was not found.
   var toolkit: String? { ToolkitFolder.find(shipped: shipped_toolkit) }

   private func make_build() -> BuildPanel
   {
      let shipped = shipped_engine
      let made = BuildPanel(settings: settings, project: { [weak self] in self?.project.file },
                            engine: { try EngineFolder.find(for: $0, shipped: shipped) },
                            save: { [weak self] in self?.save_for_programs() ?? false })
      made.on_change = { [weak self] in self?.on_change() }
      made.on_status = { [weak self] in self?.on_status($0) }
      return made
   }

   func save_for_programs() -> Bool
   {
      do
      {
         try save_all()
         return true
      }
      catch
      {
         on_status("Not saved: \(words(for: error))")
         return false
      }
   }

   /// Whether a page has unsaved changes.
   public var dirty: Bool { pages.contains(where: \.dirty) || !workspace.dirty.isEmpty }

   /// The menus beside the program's own: those of the page in front, then the build's.
   public var menus: [PageMenu] { (front === page ? page.menus : []) + [build.menu] }

   /// Brings a page to the front, also over the start page.
   public func show_page(_ id: String)
   {
      if let next = pages.first(where: { $0.id == id }), next !== front
      {
         page.disappear()
         page = next
         is_start_skipped = is_start_skipped || file == nil
         next.appear()
         on_change()
      }
   }

   /// Opens a game (reference/project.json), or one page's manifest alone. Unsaved changes are lost: ask first.
   /// - Returns: what of the game did not open.
   @discardableResult
   public func open(_ path: String) throws -> [String]
   {
      let full = Files.full_path(path)
      let files = try Studio.files(of: full)
      var problems: [String] = []
      pages.forEach { $0.close() }
      workspace.close()

      for page in pages
      {
         guard let part = files[page.file_key] else
         {
            continue
         }

         do
         {
            try page.open(part)
         }
         catch
         {
            problems.append("\(page.title): \(part) did not open (\(words(for: error)))")
         }
      }

      // A file that is one page's own and did not open leaves nothing to show.
      if files.count == 1, let problem = problems.first
      {
         file = nil
         on_change()
         throw DocumentError(problem)
      }

      file = full
      trail = Trail()
      settings.remember_file(full)
      page = pages.first { $0.file != nil } ?? pages[0]
      on_change()
      return problems
   }

   /// The files a picked file stands for, by the project manifest's keys.
   private static func files(of path: String) throws -> [String: String]
   {
      let data = try JsonText.load(path)

      switch data.text("schema")
      {
         case GameFile.PROJECT_SCHEMA:
            return try ProjectManifest.files(data, at: path).merging(["project": path]) { $1 }

         case MapFormat.WORLD_SCHEMA:
            return ["maps": path]

         case ScriptSettings.SCHEMA:
            return ["scripts": path]

         case BattleManifest.SCHEMA:
            return ["battle": path]

         case AudioFormat.SCHEMA:
            return ["audio": path]

         case AssetCompiler.SCHEMA:
            return ["assets": path]

         case BestiaryFormat.SCHEMA:
            return ["bestiary": path]

         default:
            throw DocumentError("\(Files.name(of: path)) is none of the Studio's files: a game (project.json), a " +
                                "world (world.json) or a manifest of scripts, assets, battles, the bestiary or " +
                                "audio")
      }
   }

   /// Saves every page's changes.
   public func save_all() throws
   {
      try saving
      {
         for page in pages where page.dirty
         {
            try page.save()
         }

         // Files no page holds any more, or that only a plugin changed.
         try workspace.save_dirty()
      }
      on_change()
   }
}
