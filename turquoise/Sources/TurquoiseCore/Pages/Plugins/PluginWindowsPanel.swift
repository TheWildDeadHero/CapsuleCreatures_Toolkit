/// The plugins' own windows. Their Python code draws them, so each opens in a window of the Python editor, beside this
/// program.
final class PluginWindowsPanel: PluginRunPanel
{
   static let WINDOWS = "windows"

   private static let HELP = "Plugins draw these themselves, in Python: each opens in a window of the Python editor. " +
                             "The game is saved first, and read again when the window is closed."
   private static let TITLE = "Open window"
   private static let MAP_EDITOR = "Python map editor"

   private var picked: String?

   private var panel: PluginRegistry.PanelInfo?
   {
      let all = plugins.registry.panels
      return all.first { $0.id == picked } ?? all.first
   }

   private func open(_ window: PythonTools.Window, _ title: String, _ words: [String])
   {
      attempt(PluginWindowsPanel.TITLE)
      {
         switch try plugins.tools().window(window, title, words)
         {
            case .ready(let step):
               try runs.start(step)

            case .download(let step):
               let question = "This window is drawn with PySide6, which is not installed yet. The toolkit downloads " +
                              "it from the Python package index into an environment of its own; that takes a while " +
                              "the first time."

               if host.confirm(PluginWindowsPanel.TITLE, question, action: "Download and Open")
               {
                  try runs.start(step)
               }
         }
      }
   }

   private func open(_ panel: PluginRegistry.PanelInfo)
   {
      let game = plugins.document.path

      guard panel.needs == .file else
      {
         return open(.plugin_panel, panel.title, [panel.id, game])
      }

      let question = FileQuestion("Open a file in \(panel.title)", panel.suffixes.map { String($0.drop { $0 == "." }) })

      if let path = host.open_file(question)
      {
         open(.plugin_panel, panel.title, ["--plugin", folder(of: panel.plugin), panel.id, path])
      }
   }

   private func folder(of plugin: String) -> String { plugins.registry.plugins.first { $0.id == plugin }?.folder ?? "" }

   private func open_map_editor()
   {
      let project = plugins.document
      let world = project.data.text("maps").map { Files.join(ProjectManifest.game_folder(project.path), $0) }

      if let world
      {
         open(.map_editor, PluginWindowsPanel.MAP_EDITOR, [world])
      }
      else
      {
         host.tell(PluginWindowsPanel.TITLE, "This game has no world yet.")
      }
   }

   private static func need(_ panel: PluginRegistry.PanelInfo) -> String
   {
      switch panel.needs
      {
         case .world:
            return "the game's world"

         case .game:
            return "the game"

         case .file:
            return panel.suffixes.isEmpty ? "a file" : "a file (\(panel.suffixes.joined(separator: ", ")))"

         case .nothing:
            return ""
      }
   }

   override func view() -> Node
   {
      if let waiting_view
      {
         return waiting_view
      }

      let registry = plugins.registry
      let rows = registry.panels.map { panel in
         [panel.title, registry.plugins.first { $0.id == panel.plugin }?.title ?? panel.plugin,
          PluginWindowsPanel.need(panel)].map { DataTable.Cell($0) }
      }
      let chosen = panel
      let table = DataTable([DataTable.Column("Window"), DataTable.Column("Plugin"), DataTable.Column("Opens")], rows,
                            selected: registry.panels.firstIndex { $0.id == chosen?.id }, select: { [weak self] in
         self?.picked = registry.panels[$0].id
         self?.refresh()
      }, activate: { [weak self] in self?.open(registry.panels[$0]) })

      return .column(
         .label(PluginWindowsPanel.HELP),
         rows.isEmpty ? .label("No plugin of this game has a window of its own.", .muted) : nil,
         Node(.table(table)).with(key: PluginWindowsPanel.WINDOWS, fills: true),
         .row(.button("Open window", is_primary: true) { [weak self] in chosen.map { self?.open($0) } }
                 .with(enabled: chosen != nil),
              registry.has_map_parts
                 ? .button("Open the map in the Python editor") { [weak self] in self?.open_map_editor() }
                 .with(tip: "Tools and overlays plugins add for the map are only there") : nil),
         log_view)
   }
}
