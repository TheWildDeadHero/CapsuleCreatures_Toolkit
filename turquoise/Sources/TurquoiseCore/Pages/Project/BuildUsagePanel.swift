/// What of the engine the game uses, and what of it the build leaves out.
final class BuildUsagePanel: ProjectPanel
{
   /// The keys of the tables.
   enum Key
   {
      static let MODULES = "modules"
      static let SCRIPT_OPS = "script_ops"
      static let EFFECTS = "effects"
   }

   private static let NUMBER_WIDTH = 80.0
   private static let BOX_WIDTH = 70.0

   private var usage: BuildUsage?
   private var manifest: Exclusion?
   private var problem: String?

   /// The build folder that was read; the GBA memory tab may choose another.
   private var read_folder = ""

   private var modules: [BuildUsage.ModuleRow] = []
   private var script_ops: [BuildUsage.PartRow] = []
   private var effects: [BuildUsage.PartRow] = []

   /// The names ticked to be left out, by the manifest's lists.
   private var chosen: [String: Set<String>] = [:]

   override func appear()
   {
      if usage == nil || read_folder != game.build_folder
         || manifest?.data != (try? Exclusion.read(game.document))?.data
      {
         read()
      }
   }

   private func use(_ path: String)
   {
      game.build_folder = path
      read()
   }

   private func read()
   {
      (usage, manifest, problem) = (nil, nil, nil)
      read_folder = game.build_folder

      do
      {
         manifest = try Exclusion.read(game.document)

         guard !game.build_folder.isEmpty else
         {
            throw DocumentError("choose the build folder that built the game")
         }

         usage = try BuildUsage(game.build_folder, BuildUsage.game(game.document), engine: game.engine)
      }
      catch
      {
         problem = words(for: error)
      }

      fill()
      refresh()
   }

   private func fill()
   {
      do
      {
         modules = usage?.modules(manifest) ?? []
         script_ops = try usage?.script_ops(manifest) ?? []
         effects = usage?.effect_parts(manifest) ?? []
      }
      catch
      {
         (modules, script_ops, effects) = ([], [], [])
         problem = words(for: error)
      }

      chosen = [Exclusion.MODULES: Set(modules.filter(\.is_excluded).map(\.name))]

      for part in script_ops + effects where part.is_excluded
      {
         chosen[part.list, default: []].insert(part.name)
      }
   }

   // -- choosing and saving ------------------------------------------------------------------------------------------

   private func tick(_ list: String, _ name: String, _ value: String)
   {
      if value == DataTable.TICKED
      {
         chosen[list, default: []].insert(name)
      }
      else
      {
         chosen[list]?.remove(name)
      }

      refresh()
   }

   private func take_suggestion()
   {
      guard let suggestion = usage?.suggestion else
      {
         return say("Exclude all suggested: the build folder has no suggestion for this game")
      }

      chosen = Dictionary(uniqueKeysWithValues: Exclusion.LISTS.map { ($0, Set(suggestion.names($0))) })
      refresh()
   }

   private func save()
   {
      guard let usage else
      {
         return say("Save: read a build folder that built the game first")
      }

      // In the order of the tables, whatever the order of ticking.
      let is_chosen = { (list: String, name: String) in self.chosen[list]?.contains(name) == true }
      var names = [Exclusion.MODULES: modules.map(\.name).filter { is_chosen(Exclusion.MODULES, $0) }]

      for part in script_ops + effects where is_chosen(part.list, part.name)
      {
         names[part.list, default: []].append(part.name)
      }

      attempt("Save the exclusion manifest")
      {
         let made = try Exclusion.make(usage, names, old: manifest)
         let (path, is_added) = try made.save(game.document)
         let count = { (lists: [String]) in lists.reduce(0) { $0 + (names[$1]?.count ?? 0) } }
         manifest = made
         fill()
         say("Wrote \(Files.name(of: path)): \(count([Exclusion.MODULES])) modules, " +
             "\(count([Exclusion.SCRIPT_OPS])) script ops, \(count(Exclusion.EFFECT_LISTS.map(\.key))) effect items " +
             "excluded" + (is_added ? "; the project now names it (save the project)" : "") +
             " - the next build checks it")
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private var notes: [Node]
   {
      var lines = [problem].compactMap { $0 }.map { Node.label($0, .error) }

      guard let usage else
      {
         return lines
      }

      let path = Result { try Exclusion.path(game.document) }
      let names_one: String

      switch path
      {
         case .success(let path):
            names_one = path.map { "Manifest: \($0)" }
                        ?? "The project names no manifest: Save creates \(Exclusion.DEFAULT_FILE)."

         case .failure(let error):
            names_one = words(for: error)
      }

      lines.append(.label(names_one))

      if usage.suggestion == nil
      {
         lines.append(.label("The build wrote no suggestion: build the game with an engine that has the exclusion " +
                             "manifest.", .warning))
      }

      lines.append(.label(usage.listing.map { "GBA bytes from \(Files.name(of: $0))." }
                          ?? "No GBA symbol listing in the folder: no bytes."))

      if !usage.remarks.isEmpty
      {
         let styles: [BuildUsage.Level: TextStyle] = [.error: .error, .warning: .warning, .note: .muted]
         lines.append(.label("The last build's check:", .heading))
         lines += usage.remarks.map { .label("\($0.level.rawValue): \($0.text)", styles[$0.level] ?? .normal) }
      }

      return lines
   }

   private static func columns(_ titles: String...) -> [DataTable.Column]
   {
      return titles.enumerated().map { place, title in
         place == titles.count - 1 ? DataTable.Column(title, .check, width: BOX_WIDTH)
                                   : DataTable.Column(title, width: place == 0 ? nil : NUMBER_WIDTH)
      }
   }

   private func module_table() -> Node
   {
      let rows = modules.map { row -> [DataTable.Cell] in
         let reason = row.is_suggested ? "the build says the game can leave it out"
                      : row.is_called ? "the game's own code calls it"
                      : row.users.isEmpty ? "the build does not offer it"
                      : "used: " + row.users.joined(separator: ", ")
         let box = DataTable.Cell(ticked: chosen[Exclusion.MODULES]?.contains(row.name) == true,
                                  enabled: row.is_suggested || row.is_excluded, tip: reason)
         return [DataTable.Cell(row.name), DataTable.Cell(row.users.joined(separator: ", ")),
                 DataTable.Cell(row.is_called ? "yes" : ""), DataTable.Cell(row.bytes.map(String.init) ?? ""),
                 row.is_optional ? box : DataTable.Cell("")]
      }
      let table = DataTable(BuildUsagePanel.columns("Module", "Used by", "Game code", "GBA bytes", "Excluded"), rows,
                            commit: { [weak self] row, _, value in
         self.map { $0.tick(Exclusion.MODULES, $0.modules[row].name, value) }
      })
      return Node(.table(table)).with(key: Key.MODULES, fills: true)
   }

   private func part_table(_ key: String, _ columns: [DataTable.Column], _ parts: [BuildUsage.PartRow],
                           _ used: String, _ unused: String) -> Node
   {
      let words = Dictionary(uniqueKeysWithValues: Exclusion.EFFECT_LISTS.map { ($0.key, $0.word) })
      let rows = parts.map { part in
         [DataTable.Cell(part.name)] + [words[part.list].map { DataTable.Cell($0) }].compactMap { $0 } +
         [DataTable.Cell(part.uses > 0 ? String(part.uses) : ""),
          DataTable.Cell(ticked: chosen[part.list]?.contains(part.name) == true,
                         enabled: part.is_excluded || part.uses == 0, tip: part.uses > 0 ? used : unused)]
      }
      return Node(.table(DataTable(columns, rows, commit: { [weak self] row, _, value in
         self?.tick(parts[row].list, parts[row].name, value)
      }))).with(key: key, fills: true)
   }

   override func view() -> Node
   {
      let tables = Node.split(is_horizontal: true,
         .group("Engine modules", module_table()).with(fills: true),
         .group("Script ops", part_table(Key.SCRIPT_OPS, BuildUsagePanel.columns("Script op", "Emitted", "Excluded"),
                                         script_ops, "the game's scripts emit it", "no script emits it"))
            .with(fills: true),
         .group("Effect items", part_table(Key.EFFECTS,
                                           BuildUsagePanel.columns("Effect item", "Kind", "Uses", "Excluded"), effects,
                                           "the game's battle logic uses it", "no effect program uses it"))
            .with(fills: true))

      return .column(
         .row(build_folder_row { [weak self] in self?.use($0) }.with(fills: true),
              .button("Read") { [weak self] in self?.read() }
                 .with(tip: "Read the folder's usage files again (after a build)")),
         .column(notes),
         tables.with(fills: true),
         .row(.button("Exclude all suggested") { [weak self] in self?.take_suggestion() }
                 .with(tip: "Tick every module, op and effect item the last build says the game can leave out"),
              .button("Clear")
              { [weak self] in
                 self?.chosen = [:]
                 self?.refresh()
              }.with(tip: "Exclude nothing"),
              .button("Save", is_primary: true) { [weak self] in self?.save() }
                 .with(tip: "Write the game's exclusion manifest; " +
                            "the next build checks it and leaves out its modules")))
         .with(fills: true)
   }
}
