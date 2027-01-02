/// The game's plugins: which are on, in which order they load, what each adds, and why one does not load.
final class PluginListPanel: PluginPanel
{
   static let TABLE = "plugins"
   static let DETAIL = "about"

   private enum Column: Int, CaseIterable
   {
      case on, name, state, version, folder

      var title: String
      {
         switch self
         {
            case .on:
               return "On"

            case .name:
               return "Plugin"

            case .state:
               return "State"

            case .version:
               return "Version"

            case .folder:
               return "Folder"
         }
      }
   }

   /// The widths of the columns that need little room.
   private static let WIDTHS: [Column: Double] = [.on: 34, .state: 120, .version: 130]

   private static let ADD = "Add plugin"
   private static let DETAIL_WIDTH = 340.0
   private static let HELP = "Plugins are Python code that adds to the editor and to the game's data. Turn on only " +
                             "those whose author you trust: they can do anything you can on this computer."

   private var picked = 0

   override var document: Document? { plugins.document }

   private func change(_ title: String, _ change: () throws -> Void)
   {
      if attempt(title, change)
      {
         plugins.load_if_changed()
      }
   }

   private func add()
   {
      if let folder = host.open_folder("Choose the plugin's folder (with its plugin.json)", start: nil)
      {
         change(PluginListPanel.ADD) { try PluginList.add(plugins.document, from: folder) }
      }
   }

   private func switch_on(_ entry: PluginList.Entry, _ is_on: Bool)
   {
      change(entry.title)
      {
         try is_on ? PluginList.turn_on(plugins.document, entry) : PluginList.turn_off(plugins.document, entry)
      }
   }

   private func move(_ entry: PluginList.Entry, by steps: Int)
   {
      change(entry.title)
      {
         try PluginList.move(plugins.document, entry, by: steps)
         picked += steps
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   /// Why a plugin does not run, or nil.
   private func problem(_ entry: PluginList.Entry) -> String?
   {
      return entry.problem ?? plugins.registry.problems.first { Files.real_path($0.place) == entry.folder }?.words
   }

   private func state(_ entry: PluginList.Entry) -> DataTable.Cell
   {
      if let problem = problem(entry)
      {
         var cell = DataTable.Cell(entry.is_on ? "does not load" : "cannot load", .error)
         cell.tip = problem
         return cell
      }

      guard entry.is_on else
      {
         return DataTable.Cell("off", .muted)
      }

      return plugins.is_loading ? DataTable.Cell("loading...", .muted)
         : plugins.failure != nil ? DataTable.Cell("does not run", .error) : DataTable.Cell("loaded")
   }

   /// What a loaded plugin adds, in lines.
   private func additions(_ id: String) -> [String]
   {
      let registry = plugins.registry

      func line(_ title: String, _ names: [String]) -> [String]
      {
         return names.isEmpty ? [] : ["\(title): \(names.joined(separator: ", "))"]
      }

      return line("Data on", registry.connectors.filter { $0.id == id }.flatMap { $0.points.map(\.point.rawValue) }) +
         line("Windows", registry.panels.filter { $0.plugin == id }.map(\.title)) +
         line("Commands", registry.commands.filter { $0.plugin == id }.map(\.name)) +
         line("File formats", registry.formats.filter { $0.plugin == id }.map(\.shown)) +
         line("Previews", registry.previews.filter { $0.plugin == id }.map(\.title)) +
         line("Also adds", registry.plugins.first { $0.id == id }?.adds ?? [])
   }

   private func detail(_ entry: PluginList.Entry) -> String
   {
      guard let plugin = entry.plugin else
      {
         return entry.problem ?? ""
      }

      let needs = [plugin.requires_studio.map { "editor \($0)" }].compactMap { $0 } + plugin.requires_plugins
      let parts = [problem(entry).map { "It does not load: \($0)" }, plugin.notes.isEmpty ? nil : plugin.notes,
                   additions(plugin.id).joined(separator: "\n"),
                   needs.isEmpty ? nil : "Needs: \(needs.joined(separator: ", "))", "Id: \(plugin.id)"]
      return parts.compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: "\n\n")
   }

   override func view() -> Node
   {
      let found = Compiled { try PluginList(plugins.document.data, at: plugins.document.path,
                                            toolkit: plugins.toolkit) }
      let entries = found.value?.entries ?? []
      let entry = entries.indices.contains(picked) ? entries[picked] : nil
      let is_on = entry?.is_on == true
      let failure = found.error ?? plugins.failure ?? plugins.registry.connector_problem
      let rows = entries.map { entry -> [DataTable.Cell] in
         [DataTable.Cell(ticked: entry.is_on, enabled: entry.is_on || entry.plugin != nil), DataTable.Cell(entry.title),
          state(entry), DataTable.Cell(entry.plugin?.version ?? ""), DataTable.Cell(entry.relative)]
      }
      let columns = Column.allCases.map { DataTable.Column($0.title, $0 == .on ? .check : .fixed,
                                                           width: PluginListPanel.WIDTHS[$0]) }
      let table = DataTable(columns, rows, selected: entry == nil ? nil : picked, select: { [weak self] in
         self?.picked = $0
         self?.refresh()
      }, commit: { [weak self] row, _, text in
         self?.switch_on(entries[row], text == DataTable.TICKED)
      })

      return .column(
         .label(PluginListPanel.HELP),
         failure.map { .label($0, .error) },
         .split(is_horizontal: true,
                Node(.table(table)).with(key: PluginListPanel.TABLE, fills: true),
                PluginPanel.reading(PluginListPanel.DETAIL, entry.map(detail) ?? "").with(
                   width: PluginListPanel.DETAIL_WIDTH)).with(fills: true),
         .row(.button("Add plugin...") { [weak self] in self?.add() }
                 .with(tip: "Copies a plugin's folder into the game's plugins folder and turns it on"),
              .button("Load earlier") { [weak self] in entry.map { self?.move($0, by: -1) } }
                 .with(tip: "A plugin loads after those it needs", enabled: is_on),
              .button("Load later") { [weak self] in entry.map { self?.move($0, by: 1) } }.with(enabled: is_on),
              .button("Load again") { [weak self] in self?.plugins.load() }
                 .with(tip: "Read the plugins' code again after it was changed", enabled: !plugins.folders.isEmpty)))
   }
}
