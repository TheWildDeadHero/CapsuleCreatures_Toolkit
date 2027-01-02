/// The Plugins page: which plugins the game uses, the data they keep on its records, their commands, checks and
/// windows.
///
/// A plugin's code is Python. It runs in a program of its own, which starts when the page is first shown.
public final class PluginsPage: StudioPage, PluginStore
{
   /// The ids of its tabs.
   public enum Part
   {
      public static let LIST = "plugins"
      public static let DATA = "plugin data"
      public static let COMMANDS = "plugin commands"
      public static let CHECKS = "plugin checks"
      public static let WINDOWS = "plugin windows"
   }

   private typealias Tab = (id: String, title: String, panel: PluginPanel)

   private let shipped_engine: String?
   private let shipped_toolkit: String?
   private let workspace: Workspace
   private var tabs: [Tab] = []
   private(set) var plugins: GamePlugins?
   private(set) var part = Part.LIST
   let runs = PluginRuns()

   /// The plugins of the game some battle data belongs to while only the battle data is open.
   private var lone: GamePlugins?

   /// Files as they are saved: a game's every map is read to find the data on it.
   private let files = ReadFiles()

   /// How the plugins' program is waited for.
   var threads = GamePlugins.Threads.beside

   /// The other pages: their documents are shared, and shown again after a change.
   var other_pages: () -> [StudioPage] = { [] }

   /// The map in front on the World page, and how to show one there.
   var map_in_front: () -> String? = { nil }
   var show_map: (String) -> Void = { _ in }

   init(shipped_engine: String?, shipped_toolkit: String?, workspace: Workspace)
   {
      self.shipped_engine = shipped_engine
      self.shipped_toolkit = shipped_toolkit
      self.workspace = workspace
      super.init()
      runs.on_change = { [weak self] in self?.refresh() }
   }

   public override var id: String { "plugins" }
   public override var title: String { "Plugins" }
   public override var file_key: String { "project" }
   public override var inner_panels: [Panel] { tabs.map(\.panel) }

   private var panel: PluginPanel? { tabs.first { $0.id == part }?.panel }

   // -- documents ----------------------------------------------------------------------------------------------------

   func find(_ path: String) -> Document?
   {
      // Pages open their files when they are asked for them, so only a document with changes counts as open here.
      let place = Files.real_path(path)
      return changed.first { Files.real_path($0.path) == place } ?? workspace.find(place)
   }

   func read(_ path: String) throws -> JsonObject { try find(path)?.data ?? files.read(path) }

   func document(_ path: String) throws -> Document
   {
      for page in other_pages()
      {
         if let shared = try page.document(at: path)
         {
            return shared
         }
      }

      return try workspace.find(path) ?? workspace.open(path, schema: PluginFiles.schema(of: path), for: self)
   }

   var changed: [Document]
   {
      var found = workspace.dirty

      for document in other_pages().flatMap(\.unsaved) where !found.contains(where: { $0 === document })
      {
         found.append(document)
      }

      return found
   }

   public override var dirty: Bool { plugins != nil && !workspace.dirty.isEmpty }
   public override var undo_label: String? { panel?.document?.undo_label }
   public override var redo_label: String? { panel?.document?.redo_label }

   // -- files --------------------------------------------------------------------------------------------------------

   public override func open_file(_ path: String) throws
   {
      let opened = make_plugins(try workspace.open(path, schema: GameFile.PROJECT_SCHEMA, for: self), at: path)
      opened.on_change = { [weak self] in self?.refresh() }
      plugins = opened

      let data = PluginDataPanel(opened)
      data.map_in_front = { [weak self] in self?.map_in_front() }
      let checks = PluginChecksPanel(opened)
      checks.show_map = { [weak self] in self?.show_map($0) }
      tabs = [(Part.LIST, "Plugins", PluginListPanel(opened)),
              (Part.DATA, "Data", data),
              (Part.COMMANDS, "Commands", PluginCommandsPanel(opened, runs)),
              (Part.CHECKS, "Checks", checks),
              (Part.WINDOWS, "Windows", PluginWindowsPanel(opened, runs))]

      for panel in tabs.map(\.panel)
      {
         panel.host = host
         panel.on_status = { [weak self] in self?.say($0) }
         panel.on_change = { [weak self] in self?.refresh() }
      }
   }

   private func make_plugins(_ document: Document, at path: String) -> GamePlugins
   {
      let toolkit = ToolkitFolder.find(shipped: shipped_toolkit)
      let is_shipped = shipped_toolkit.map { shipped in
         toolkit.map { PlainPath.is_inside($0, Files.full_path(shipped)) } == true
      } ?? false
      return GamePlugins(document, self, toolkit: toolkit,
                         engine: try? EngineFolder.find(for: path, shipped: shipped_engine),
                         is_toolkit_shipped: is_shipped, threads: threads)
   }

   /// Follows a rename in battle data into the plugins' data and through the plugins' own steps.
   func follow(_ project: BattleProject, _ rename: BattleProject.Rename) throws -> [String]
   {
      guard let found = try plugins ?? plugins_of_battle(project), !found.folders.isEmpty else
      {
         return []
      }

      found.load_and_wait()

      if let failure = found.failure, rename.new != nil
      {
         say("The plugins' data did not follow the rename: \(failure)")
      }

      return try found.follow(project, rename)
   }

   private func plugins_of_battle(_ project: BattleProject) throws -> GamePlugins?
   {
      guard let manifest = ProjectManifest.find(for: project.battle.path) else
      {
         return nil
      }

      if lone?.document.path != manifest
      {
         lone = make_plugins(try Document.open(manifest, schema: GameFile.PROJECT_SCHEMA), at: manifest)
      }

      return lone
   }

   public override func close_file()
   {
      (plugins, lone, tabs, part) = (nil, nil, [], Part.LIST)
      workspace.release(self)
   }

   public override func appear()
   {
      plugins?.load_if_changed()
      panel?.appear()
      refresh()
   }

   public override func save() throws
   {
      let written = try workspace.save_dirty()
      refresh()

      if !written.isEmpty
      {
         say("Saved " + written.map(Files.name(of:)).joined(separator: ", "))
      }
   }

   public override func undo() { step { $0.undo() } }

   public override func redo() { step { $0.redo() } }

   private func step(_ take: (Document) -> Bool)
   {
      if let document = panel?.document, take(document)
      {
         appear()
      }
   }

   /// The battle templates the game's plugins give new games; loads the plugins when they are not yet.
   func templates() -> [(plugin: String, path: String)]
   {
      guard let plugins, !plugins.folders.isEmpty else
      {
         return []
      }

      plugins.load_and_wait()
      return plugins.registry.templates
   }

   /// Brings a tab to the front.
   public func show(_ next: String)
   {
      part = next
      appear()
   }

   public override var parts: [PagePart] { tabs.map { PagePart($0.id, $0.title) } }
   public override var front_part: String? { panel == nil ? nil : part }
   public override func show_part(_ id: String) { show(id) }

   public override func view() -> Node
   {
      guard let panel else
      {
         return .column(.label("No game is open", .heading), .label("Open a game to see and choose its plugins."))
      }

      return Node(.tabs(Tabs(tabs.map { Tabs.Tab($0.id, $0.title) }, selected: part,
                             content: panel.view().with(key: part, fills: true))
      { [weak self] in
         self?.show($0)
      })).with(fills: true)
   }
}
