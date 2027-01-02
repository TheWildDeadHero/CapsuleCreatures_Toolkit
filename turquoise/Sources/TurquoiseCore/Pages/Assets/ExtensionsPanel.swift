/// The operations a game adds to the engine's machines, as its manifests list them: what each does, how often scripts
/// use it, how large it is, and what the engine's checks say. The manifests are source files; nothing here changes
/// them.
final class ExtensionsPanel: AssetPanel
{
   enum Key
   {
      static let FILES = "extension files"
      static let PROGRESS = "extension tables"
      static let CLASSES = "native classes"
      static let OPERATIONS = "operations"
   }

   private typealias Kind = ExtensionWords.Kind

   private static let LEFT_WIDTH = 320.0
   private static let LIST_WIDTH = 640.0
   private static let ALL_TABLES = "(every table)"
   private static let JSON = ["json"]
   private static let LISTINGS = ["txt", "nm"]
   private static let NOTHING = "-"
   private static let FILTERS: [(name: String, kinds: [Kind])] = [
      ("All operations", Kind.allCases), ("Natives", [.native]), ("Aliases", [.alias]), ("Generic ones", [.generic]),
   ]

   private var list: ExtensionList?
   private var table: String?
   private var filter = 0
   private var wanted = ""
   private var selected = 0

   private var shown: [ExtensionRow]
   {
      return list?.rows(table, ExtensionsPanel.FILTERS[filter].kinds, containing: wanted) ?? []
   }

   // -- opening ------------------------------------------------------------------------------------------------------

   private func load(_ title: String, _ sources: ExtensionList.Sources)
   {
      attempt(title)
      {
         let read = try ExtensionList(sources)
         (list, table, selected) = (read, nil, 0)
         say("\(read.rows.count) operations in \(sources.manifests.count) manifests")
      }
   }

   private func open_manifests()
   {
      let title = "Open extension manifests"
      let paths = host.open_files(FileQuestion(title, ExtensionsPanel.JSON))

      if !paths.isEmpty
      {
         load(title, .init(manifests: paths))
      }
   }

   /// Opens the native functions of a game's scripts, wherever they lie in its folders.
   private func open_game()
   {
      guard let content = host.open_folder("The game's imported content") else
      {
         return
      }

      let folders = [content] + [host.open_folder("The game's build folder (Cancel: none)")].compactMap { $0 }

      if let found = ExtensionList.game(project.engine, in: folders)
      {
         load("Open game", found)
      }
      else
      {
         host.tell("Open game",
                   "There are no script natives (natives_vm_ext.json) in \(folders.joined(separator: ", ")).")
      }
   }

   private func add_usage()
   {
      let title = "Add usage records"

      if var sources = list?.sources
      {
         let paths = host.open_files(FileQuestion(title, ExtensionsPanel.JSON))
         sources.usage += paths

         if !paths.isEmpty
         {
            load(title, sources)
         }
      }
   }

   private func add_sizes()
   {
      let title = "Add GBA sizes"

      if var sources = list?.sources, let path = host.open_file(FileQuestion(title, ExtensionsPanel.LISTINGS))
      {
         sources.sizes = path
         load(title, sources)
      }
   }

   private func copy_report()
   {
      if let list
      {
         host.copy(list.report)
         say("The natives' report is on the clipboard")
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private static func table(_ titles: [String], _ rows: [[String]]) -> Node
   {
      return Node(.table(DataTable(titles.map { .init($0) }, rows.map { $0.map { .init($0) } })))
   }

   private var files_view: Node
   {
      let engine = project.engine
      let sources = list?.sources ?? .init(manifests: [])
      let named = sources.manifests.map { ("Manifest", $0) } + sources.usage.map { ("Usage", $0) } +
                  [sources.sizes].compactMap { $0 }.map { ("Sizes", $0) }
      let files = named.map { [$0, Files.name(of: $1)] }

      let progress = (list?.progress ?? []).map { table in
         [table.table, "\(table.rows.count)", "\(table.count(.generic))",
          "\(table.count(.alias)) (\(table.alias_percent)%)",
          "\(table.count(.native))", "\(table.proven)", ExtensionsPanel.text(table.unused)]
      }

      let classes = (list?.native_classes ?? []).map { [$0.name, "\($0.natives)", "\($0.uses)"] }

      return .column(
         .row(Node.button("Open manifests...") { [weak self] in self?.open_manifests() }
                 .with(tip: "The extension manifests of one game"),
              Node.button("Open game...") { [weak self] in self?.open_game() }
                 .with(tip: "A game's script natives: its imported content, then its build folder")),
         .row(Node.button("Sample") { [weak self] in self?.load("Sample", ExtensionList.sample(engine)) }
                 .with(tip: "The engine's own example with simple shapes"),
              Node.button("Script sample") { [weak self] in
                 self?.load("Script sample", ExtensionList.script_sample(engine))
              }.with(tip: "The engine's field script machine with an example of natives")),
         .row(Node.button("Add usage...") { [weak self] in self?.add_usage() }
                 .with(tip: "Records of how often scripts use each operation", enabled: list != nil),
              Node.button("Add GBA sizes...") { [weak self] in self?.add_sizes() }
                 .with(tip: "A listing of a GBA build made by nm -S -C", enabled: list != nil)),
         Node.split(is_horizontal: false,
                    ExtensionsPanel.table(["Kind", "File"], files).with(key: Key.FILES),
                    ExtensionsPanel.table(["Table", "All", "Generic", "Aliases", "Natives", "Proven", "Unused"],
                                          progress)
                       .with(key: Key.PROGRESS),
                    ExtensionsPanel.table(["Natives by reason", "Natives", "Uses"], classes).with(key: Key.CLASSES))
            .with(fills: true))
   }

   private static func text(_ number: Int?) -> String { number.map(String.init) ?? NOTHING }

   private static func words(_ row: ExtensionRow) -> [String]
   {
      let operation = row.operation
      let bytes = row.bytes.map(String.init) ?? row.owner_bytes.map { "\($0) (owner)" } ?? NOTHING
      return [row.table, operation.number, operation.name, row.kind.rawValue, operation.owner,
              operation.waits ? "yes" : "", text(operation.size), bytes, text(row.uses),
              row.is_implemented.map { $0 ? "yes" : "no" } ?? NOTHING, row.milestone]
   }

   private var operations_view: Node
   {
      let titles = ["Table", "Number", "Name", "Kind", "Owner", "Waits", "Bytes", "GBA bytes", "Uses", "Implemented",
                    "Milestone"]
      let rows = shown.map { ExtensionsPanel.words($0).map { DataTable.Cell($0) } }
      selected = rows.indices.contains(selected) ? selected : 0

      let table = DataTable(titles.map { .init($0) }, rows, selected: rows.isEmpty ? nil : selected)
      { [weak self] in
         self?.selected = $0
         self?.refresh()
      }

      return .column(
         .row(.choice("Table", [ExtensionsPanel.ALL_TABLES] + (list?.tables ?? []),
                      self.table ?? ExtensionsPanel.ALL_TABLES)
              { [weak self] name in
                 self?.table = name == ExtensionsPanel.ALL_TABLES ? nil : name
                 self?.filtered()
              },
              .choice("Show", ExtensionsPanel.FILTERS.map(\.name),
                      ExtensionsPanel.FILTERS[filter].name) { [weak self] name in
                 self?.filter = ExtensionsPanel.FILTERS.firstIndex { $0.name == name } ?? 0
                 self?.filtered()
              },
              Node.text("Find", wanted, placeholder: "Name or reason") { [weak self] in
                 self?.wanted = $0
                 self?.filtered()
              }.with(fills: true)),
         Node(.table(table)).with(key: Key.OPERATIONS, fills: true))
   }

   private func filtered()
   {
      selected = 0
      refresh()
   }

   /// What there is to say of an operation, a line each.
   private static func lines(_ row: ExtensionRow) -> [String]
   {
      let operation = row.operation
      let owner = operation.owner.isEmpty ? NOTHING : operation.owner
      let steps = row.steps.map { "   " + $0 }
      var lines = ["\(operation.name) (\(operation.number)) in \(row.table): \(row.kind.rawValue), " +
                   "\(row.manifest.name)",
                   "Owner \(owner), tier \(operation.tier)\(operation.waits ? ", may wait" : "")",
                   "Operands: " + (row.operands.isEmpty ? "none" : row.operands.joined(separator: ", "))]

      if row.kind == .native
      {
         lines += ["Native: \(operation.symbol)", "Reason: \(operation.reason)"]

         if let is_implemented = row.is_implemented
         {
            lines += ["Implemented by the game: \(is_implemented ? "yes" : "no (its generic stand-in)")",
                      "Milestone: \(row.milestone.isEmpty ? NOTHING : row.milestone), class: " +
                      ExtensionList.class_name(operation.reason),
                      "Owner's GBA bytes: \(text(row.owner_bytes))"]
         }

         lines += steps.isEmpty ? [] : ["Alias candidate (\(operation.parity)):"] + steps
      }
      else
      {
         lines += ["Steps:"] + steps
      }

      return lines + (operation.glitches.isEmpty ? [] : ["Glitch hooks: \(operation.glitches.joined(separator: ", "))"])
   }

   private var details_view: Node
   {
      let rows = shown
      let lines = rows.indices.contains(selected) ? ExtensionsPanel.lines(rows[selected]) : []
      let checks = (list?.errors ?? []).map { Node.label("Error: \($0)", .error) } +
                   (list?.warnings ?? []).map { Node.label("Warning: \($0)", .warning) }

      return .column(
         Node.split(is_horizontal: false,
                    .scroll(.column(lines.map { .label($0) })),
                    .scroll(.column(checks.isEmpty
                                    ? [.label("The checks find no errors and no warnings.", .muted)] : checks)))
            .with(fills: true),
         Node.button("Copy report") { [weak self] in self?.copy_report() }
            .with(tip: "The natives with their reasons, owners and sizes"))
   }

   override func view() -> Node
   {
      let files = files_view.with(width: ExtensionsPanel.LEFT_WIDTH)

      guard list != nil else
      {
         return .split(is_horizontal: true, files,
                       Node.label("Open a game's manifests to see what it adds to the engine's machines.", .muted)
                          .with(fills: true))
      }

      return Node.split(is_horizontal: true, files, operations_view.with(width: ExtensionsPanel.LIST_WIDTH),
                        details_view)
         .with(fills: true)
   }
}
