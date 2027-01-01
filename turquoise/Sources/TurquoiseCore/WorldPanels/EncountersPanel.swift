import Foundation

/// The Encounters tab: how creatures are met in the world, and which of them each map's encounter tables give.
final class EncountersPanel: MapPanel
{
   /// The keys of the panel's controls.
   enum Key
   {
      static let FILES = "encounter files"
      static let METHODS = "methods"
      static let CONDITIONS = "conditions"
      static let TABLES = "encounter tables"
      static let ENTRIES = "entries"
      static let REMOVE_TABLE = "remove table"
      static let REMOVE_ENTRY = "remove entry"

      /// The buttons for methods and for conditions are named alike: their keys start with the kind.
      static func button(_ kind: EncounterEdits.Named, _ action: String) -> String { "\(action) \(kind.rawValue)" }
   }

   /// The columns of the entries, in order, with the fields they show.
   private static let COLUMNS = [("Species", "species"), ("Levels", "levels"), ("Weight", "weight"),
                                 ("Requires", "requires"), ("Excludes", "excludes"), ("Modifiers", "modifiers"),
                                 ("Share", "")]

   /// The file list's entry of the shared tables. A map's name has no '/', so none is called this.
   private static let SHARED = "/shared"

   private static let FILES_WIDTH = 270.0
   private static let TABLES_WIDTH = 540.0
   private static let WORLD_LIST_HEIGHT = 90.0
   private static let NUMBER_WIDTH = 60.0
   private static let SHARE_WIDTH = 60.0
   private static let PERCENT = 100.0
   private static let MOST_PROBLEMS = 8
   private static let NEW_LEVEL = 5
   private static let NEW_WEIGHT = 10
   private static let RATE_TIP = "Odds that a step (or a script's roll) starts an encounter: \"1/10\", \"12.5%\", 1 = always. " +
                                 "Empty on a table that uses a shared one: the shared table's"
   private static let ENTRIES_TIP = "Levels: 5 or 3-5. Requires and Excludes: conditions (a, b). Modifiers: \"rain x0, " +
                                    "night x2\". Share: how often the entry comes up under the conditions ticked below"

   /// Shows a map in the Map tab.
   var on_show_map: (String) -> Void = { _ in }

   /// Whether the tables maps share are shown instead of a map's.
   private var shows_shared = false
   private var table = 0
   private var entry: Int?
   private var method: String?
   private var condition: String?

   /// The conditions the shares are told for.
   private var active: Set<String> = []

   /// What the battle data gives, and the revision of the world it was read at.
   private var species: (revision: Int, found: Compiled<(names: [String], level_max: Int)>)?

   /// The compiler's words, and what they were found for.
   private var checked: (state: String, error: String?)?

   private var data: JsonObject { world.file.data }

   override func appear(map: String?)
   {
      super.appear(map: map)

      if map != nil && map_name == map
      {
         shows_shared = false
      }

      // The battle data may have been saved from its own page since.
      (species, checked) = (nil, nil)
   }

   override func view() -> Node
   {
      settle_map()
      let conditions = EncounterEdits.conditions(data)
      active.formIntersection(conditions)
      table = min(table, max(0, tables.count - 1))

      return Node.split(is_horizontal: true, files_view.with(width: EncountersPanel.FILES_WIDTH),
                        tables_view.with(width: EncountersPanel.TABLES_WIDTH), entries_view(conditions).with(fills: true))
         .with(fills: true)
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   /// The file of the tables shown, or nil when there is none yet.
   private var file: Document?
   {
      return shows_shared ? try? EncounterEdits.shared_file(world) : map_name.flatMap { try? EncounterEdits.file(world, of: $0) }
   }

   private var tables: [JsonObject] { EncounterEdits.tables(file?.data) }

   /// The chosen table, or nil when there is none.
   private var chosen: JsonObject? { tables.indices.contains(table) ? tables[table] : nil }

   /// The species encounters may name, read again after a change of the world.
   private var found_species: Compiled<(names: [String], level_max: Int)>
   {
      if let species, species.revision == world.file.revision
      {
         return species.found
      }

      let found = Compiled { try EncounterEdits.species(world) }
      species = (world.file.revision, found)
      return found
   }

   private func show(shared: Bool, map: String? = nil)
   {
      (shows_shared, table, entry) = (shared, 0, nil)

      if let map
      {
         show_map(map)
      }
      else
      {
         refresh()
      }
   }

   // -- files and the world's settings -------------------------------------------------------------------------------

   private var files_view: Node
   {
      let shared = (try? EncounterEdits.shared_file(world)).map { "\(EncounterEdits.tables($0.data).count)" } ?? "none yet"

      let maps = world.map_names.map { name -> ListEntry in
         let count = (try? EncounterEdits.file(world, of: name)).map { EncounterEdits.tables($0.data).count }
         return ListEntry(name, name, detail: count.map { "\($0) tables" } ?? "no encounters")
      }

      let entries = [ListEntry(EncountersPanel.SHARED, "Shared tables", detail: shared)] + maps
      let files = EntryList(entries, selected: shows_shared ? EncountersPanel.SHARED : map_name) { [weak self] id in
         self?.show(shared: id == EncountersPanel.SHARED, map: id == EncountersPanel.SHARED ? nil : id)
      }

      return .column(.label("Encounter files"), Node(.list(files)).with(key: Key.FILES, fills: true), follow_check,
                     .group("World", world_view))
   }

   private var world_view: Node
   {
      let battle: Node

      switch (EncounterEdits.battle_file(data), found_species)
      {
         case (nil, _):
            battle = .label("Battle data: none yet (species can't be checked)", .muted)

         case (let file?, .ready(let found)):
            battle = .label("Battle data: \(file) (\(found.names.count) species, levels up to \(found.level_max))", .muted)

         case (_, .failed(let error)):
            battle = .label("Battle data: \(error)", .error)
      }

      let methods = EncounterEdits.methods(data).map { method -> ListEntry in
         let name = method["name"].words
         let vehicles = method.texts("vehicles").joined(separator: ", ")
         return ListEntry(name, name, detail: EncounterEdits.trigger(method) + (vehicles.isEmpty ? "" : ": " + vehicles))
      }

      return .column(
         battle,
         .button("Battle data...") { [weak self] in self?.choose_battle() }
            .with(tip: "The battle manifest whose species encounters name"),
         .label("Methods (how creatures are met)"),
         Node(.list(EntryList(methods, selected: method) { [weak self] in
            self?.method = $0
            self?.refresh()
         })).with(key: Key.METHODS, height: EncountersPanel.WORLD_LIST_HEIGHT),
         .row(button(.method, "Add", "A new method: a step on an encounter cell, or game code (a lure, a search, ...)") {
                 [weak self] in self?.add_method()
              },
              button(.method, "Edit", "What rolls it, and the movement modes it works for", needs: method) {
                 [weak self] in self?.edit_method()
              },
              button(.method, "Rename", "Renames it everywhere", needs: method) { [weak self] in self?.rename(.method) },
              button(.method, "Remove", "Only when no table uses it", needs: method) { [weak self] in
                 self?.remove(.method)
              }),
         .label("Conditions (switches game code sets)"),
         Node(.list(EntryList(EncounterEdits.conditions(data).map { ListEntry($0, $0) }, selected: condition) { [weak self] in
            self?.condition = $0
            self?.refresh()
         })).with(key: Key.CONDITIONS, height: EncountersPanel.WORLD_LIST_HEIGHT),
         .row(button(.condition, "Add", "Such as night, rain or swarm") { [weak self] in self?.add_condition() },
              button(.condition, "Rename", "Renames it everywhere", needs: condition) { [weak self] in
                 self?.rename(.condition)
              },
              button(.condition, "Remove", "Only when no table uses it", needs: condition) { [weak self] in
                 self?.remove(.condition)
              }))
   }

   private func button(_ kind: EncounterEdits.Named, _ action: String, _ tip: String, _ click: @escaping () -> Void) -> Node
   {
      return .button(action, click).with(key: Key.button(kind, action), tip: tip)
   }

   /// A button that works on a chosen name.
   private func button(_ kind: EncounterEdits.Named, _ action: String, _ tip: String, needs name: String?,
                       _ click: @escaping () -> Void) -> Node
   {
      return button(kind, action, tip, click).with(enabled: name != nil)
   }

   private func choose_battle()
   {
      let folder = Files.folder(of: world.file.path)

      if let path = host.open_file(FileQuestion("Battle data", ["json"], folder: folder))
      {
         change("Battle data") { EncounterEdits.set_battle($0, Files.relative(path, to: folder)) }
      }
   }

   private func ask(_ title: String, _ label: String, start: String = "") -> String?
   {
      return host.ask_text(title, label, start: start)?.trimmed
   }

   private func add_method()
   {
      var (name, trigger) = ("", EncounterCompiler.STEP)

      let form = FormPanel { form in
         .column(.text("Name", name, placeholder: "walk, swim, lure") {
                    name = $0.trimmed
                    form.refresh()
                 },
                 EncountersPanel.trigger_choice(trigger) {
                    trigger = $0
                    form.refresh()
                 })
      }

      if host.show_form("Add method", form, action: "Add"),
         change("Add method", { try EncounterEdits.add_method($0, name, trigger: trigger) })
      {
         method = name
         refresh()
      }
   }

   private static func trigger_choice(_ trigger: String, _ pick: @escaping (String) -> Void) -> Node
   {
      return .choice("Rolled by", EncounterCompiler.TRIGGERS, trigger, pick)
         .with(tip: "step: arriving on an encounter cell; script: game code, such as a lure or a search")
   }

   private func edit_method()
   {
      guard let name = method, let method = EncounterEdits.methods(data).first(where: { $0.text("name") == name }) else
      {
         return
      }

      let classes = WorldRules.vehicle_names(data)
      let own = method.texts("vehicles")
      var (trigger, chosen) = (EncounterEdits.trigger(method), Set(own.isEmpty ? classes : own))

      let form = FormPanel { form in
         .column([EncountersPanel.trigger_choice(trigger) {
                     trigger = $0
                     form.refresh()
                  },
                  .label("Movement modes it works for")]
                 + classes.map { mode in
                    Node.check(mode, chosen.contains(mode)) { _ in
                       chosen.formSymmetricDifference([mode])
                       form.refresh()
                    }.with(enabled: trigger == EncounterCompiler.STEP)
                 })
      }

      if host.show_form("Method \(name)", form, action: "Change")
      {
         // All of them are not listed: a mode added later is one of them too.
         let is_every = trigger != EncounterCompiler.STEP || chosen.count == classes.count
         let vehicles = is_every ? nil : classes.filter(chosen.contains)
         change("Method") { try EncounterEdits.set_method($0, name, trigger: trigger, vehicles: vehicles) }
      }
   }

   private func add_condition()
   {
      if let name = ask("Add condition", "Condition name, such as night, rain or swarm"),
         change("Add condition", { try EncounterEdits.add_condition($0, name) })
      {
         condition = name
         refresh()
      }
   }

   private func rename(_ kind: EncounterEdits.Named)
   {
      if let old = kind == .method ? method : condition,
         let new = ask("Rename \(kind.what)", "New name for \(old)", start: old), new != old,
         edit("Rename \(kind.what)", { try EncounterEdits.rename(world, kind, old, to: new) })
      {
         (method, condition) = kind == .method ? (new, condition) : (method, new)
         refresh()
      }
   }

   private func remove(_ kind: EncounterEdits.Named)
   {
      if let name = kind == .method ? method : condition,
         edit("Remove \(kind.what)", { try EncounterEdits.remove(world, kind, name) })
      {
         (method, condition) = kind == .method ? (nil, condition) : (method, nil)
         refresh()
      }
   }

   // -- tables -------------------------------------------------------------------------------------------------------

   private var tables_view: Node
   {
      let title = shows_shared ? "Shared tables" : "Map \(map_name ?? "-")"
      let none = shows_shared ? "none yet; Add shared table... creates their file"
                              : "no encounter file yet; Add table creates one"

      return .column(.label("\(title): \(file.map { Files.name(of: $0.path) } ?? none)"), table_list,
                     shows_shared ? shared_buttons : map_buttons, properties)
   }

   private var table_list: Node
   {
      let cells = shows_shared ? [:] : map.map { EncounterEdits.cells($0.data) } ?? [:]

      let rows = tables.map { table -> [DataTable.Cell] in
         let (rate, entries) = EncounterEdits.resolved(world, table)
         let odds = EncounterEdits.describe(rate: rate)
         let shared = table.has("table") ? " (shared \(table["table"].words))" : ""
         let texts = shows_shared
            ? [table["name"].words, odds, "\(entries.count)"]
            : [table["slot"].words, table["method"].words, EncounterEdits.label(table), odds, "\(entries.count)\(shared)",
               "\(table.integer("slot").flatMap { cells[$0]?.count } ?? 0)"]
         return texts.map { DataTable.Cell($0) }
      }

      let titles = shows_shared ? ["Name", "Rate", "Entries"] : ["Slot", "Method", "Label", "Rate", "Entries", "Cells"]
      let columns = titles.map { DataTable.Column($0, width: ["Slot", "Cells"].contains($0) ? EncountersPanel.NUMBER_WIDTH : nil) }

      return Node(.table(DataTable(columns, rows, selected: chosen == nil ? nil : table, select: { [weak self] in
         self?.table = $0
         self?.entry = nil
         self?.refresh()
      }))).with(key: Key.TABLES, fills: true)
   }

   private var map_buttons: Node
   {
      return .column(
         .row(.button("Add table") { [weak self] in self?.add_table() }
                 .with(tip: "A table for the first slot without one", enabled: map != nil),
              .button("Remove") { [weak self] in self?.remove_table() }
                 .with(key: Key.REMOVE_TABLE, enabled: chosen != nil),
              .button("Show on map") { [weak self] in self?.map_name.map { self?.on_show_map($0) } }
                 .with(tip: "Open this map in the Map tab", enabled: map != nil)),
         .row(.button("Use shared...") { [weak self] in self?.link() }
                 .with(tip: "Roll a shared table's entries instead", enabled: chosen != nil),
              .button("Copy shared here") { [weak self] in self?.unlink() }
                 .with(tip: "Copy the shared table's entries into this table, to change them here",
                       enabled: chosen?.has("table") == true)))
   }

   private var shared_buttons: Node
   {
      return .row(.button("Add shared table...") { [weak self] in self?.add_shared() },
                  .button("Rename...") { [weak self] in self?.rename_shared() }
                     .with(tip: "Renames it in every map using it", enabled: chosen != nil),
                  .button("Remove") { [weak self] in self?.remove_shared() }
                     .with(key: Key.REMOVE_TABLE, tip: "Only when no map uses it", enabled: chosen != nil))
   }

   private var properties: Node
   {
      let table = chosen ?? JsonObject()
      let is_own = chosen != nil && !shows_shared
      let odds = EncounterEdits.describe(rate: EncounterEdits.resolved(world, table).rate)

      return .column(
         shows_shared ? nil : .number("Slot", table.integer("slot") ?? 0, EncounterEdits.SLOTS) { [weak self] slot in
            self?.change_table { try EncounterEdits.set_table($0, $1, slot: slot) }
         }.with(tip: "Encounter cells of this slot use this table (paint them with the Encounters tool of the Map tab)",
                enabled: is_own),
         shows_shared ? nil : .choice("Method", EncounterEdits.method_names(data), table.text("method")) { [weak self] name in
            self?.change_table { try EncounterEdits.set_table($0, $1, method: name) }
         }.with(enabled: is_own),
         shows_shared ? nil : .text("Label", EncounterEdits.label(table), placeholder: "only shown here") { [weak self] text in
            self?.change_table { try EncounterEdits.set_table($0, $1, label: text.trimmed) }
         }.with(enabled: is_own),
         .row(.text("Rate", EncounterEdits.text(rate: table["rate"])) { [weak self] in self?.set_rate($0.trimmed) }
                 .with(tip: EncountersPanel.RATE_TIP, enabled: chosen != nil, fills: true),
              .label(chosen == nil ? "" : odds, .muted)),
         table.has("table") ? .label("Its entries are the shared table \(table["table"].words)'s.", .muted) : nil)
   }

   /// Changes the chosen table's file; the work gets its data and the table's place in it.
   @discardableResult
   private func change_table(_ label: String = "Encounter table", _ work: (JsonObject, Int) throws -> Void) -> Bool
   {
      let index = table
      return file.map { change(label, in: $0) { try work($0, index) } } ?? false
   }

   private func set_rate(_ text: String)
   {
      if shows_shared
      {
         change_table { try EncounterEdits.set_shared_rate($0, $1, .string(text)) }
      }
      else
      {
         change_table { try EncounterEdits.set_table($0, $1, rate: text.isEmpty ? .null : .string(text)) }
      }
   }

   private func add_table()
   {
      guard let name = map_name, let map else
      {
         return
      }

      let method = chosen?.text("method") ?? EncounterEdits.method_names(data).first ?? EncounterCompiler.STEP
      let used = Set(tables.filter { $0.text("method") == method }.compactMap { $0.integer("slot") })

      // Slots that have encounter cells first.
      let slots = EncounterEdits.cells(map.data).keys.sorted() + EncounterEdits.SLOTS

      guard let slot = slots.first(where: { !used.contains($0) }) else
      {
         say("Every slot has a \(method) table")
         return
      }

      add_to_file("Add table", { try EncounterEdits.file_or_new(self.world, of: name) })
      {
         try EncounterEdits.add_table($0, slot: slot, method: method)
      }
   }

   /// Adds a table to a file, which is made when there is none, in one undo step.
   private func add_to_file(_ label: String, _ find: () throws -> Document, _ add: (JsonObject) throws -> Int)
   {
      var (added, changed): (Int, Document?) = (0, nil)

      let is_done = attempt(label)
      {
         try EditGroup.run(label)
         {
            let file = try find()
            try file.edit(label) { added = try add(file.data) }
            changed = file
         }
      }

      if is_done
      {
         (table, entry) = (added, nil)

         // Undo takes this step back from here on.
         edit(label, in: changed) {}
      }
   }

   private func remove_table()
   {
      if change_table("Remove table", { try EncounterEdits.remove_table($0, $1) })
      {
         entry = nil
         refresh()
      }
   }

   private func link()
   {
      let names = EncounterEdits.tables((try? EncounterEdits.shared_file(world))?.data).compactMap { $0.text("name") }

      guard var name = names.first else
      {
         say("Add shared tables first: choose Shared tables in the list")
         return
      }

      let has_entries = chosen?.objects("entries").isEmpty == false

      let form = FormPanel { form in
         .column(.choice("Shared table", names, name) {
                    name = $0
                    form.refresh()
                 },
                 has_entries ? .label("It replaces this table's own entries. Undo brings them back.", .warning) : nil)
      }

      if host.show_form("Use shared table", form, action: "Use")
      {
         entry = nil
         change_table("Use shared table") { try EncounterEdits.link($0, $1, name) }
      }
   }

   private func unlink()
   {
      change_table("Copy shared table") { [world] in try EncounterEdits.unlink(world, $0, $1) }
   }

   private func add_shared()
   {
      if let name = ask("Add shared table", "Name, by which maps use it")
      {
         add_to_file("Add shared table", { try EncounterEdits.shared_file_or_new(self.world) })
         {
            try EncounterEdits.add_shared($0, name)
         }
      }
   }

   private func rename_shared()
   {
      if let old = chosen?.text("name"), let new = ask("Rename shared table", "New name for \(old)", start: old), new != old
      {
         edit("Rename shared table", in: file) { try EncounterEdits.rename(world, .shared, old, to: new) }
      }
   }

   private func remove_shared()
   {
      if let name = chosen?.text("name")
      {
         edit("Remove shared table", in: file) { try EncounterEdits.remove(world, .shared, name) }
      }
   }

   // -- entries ------------------------------------------------------------------------------------------------------

   private func entries_view(_ conditions: [String]) -> Node
   {
      let can_change = chosen != nil && chosen?.has("table") == false
      let count = can_change ? chosen?.objects("entries").count ?? 0 : 0
      entry = entry.flatMap { $0 < count ? $0 : nil }

      let checks = conditions.map { name in
         Node.check(name, active.contains(name)) { [weak self] _ in
            self?.active.formSymmetricDifference([name])
            self?.refresh()
         }.with(key: "preview \(name)")
      }

      let found = problems

      return .column(
         .label("Entries"), entry_list(can_change),
         .row(.button("Add entry") { [weak self] in self?.add_entry() }.with(enabled: can_change),
              .button("Remove") { [weak self] in self?.remove_entry() }.with(key: Key.REMOVE_ENTRY, enabled: entry != nil),
              .button("Up") { [weak self] in self?.move_entry(by: -1) }.with(enabled: entry.map { $0 > 0 } ?? false),
              .button("Down") { [weak self] in self?.move_entry(by: 1) }
                 .with(enabled: entry.map { $0 + 1 < count } ?? false)),
         checks.isEmpty ? nil : .row([.label("Shares with:")] + checks),
         MapPanel.problem_list(Array(found.prefix(EncountersPanel.MOST_PROBLEMS)), none: "No encounter problems."),
         found.count > EncountersPanel.MOST_PROBLEMS
            ? .label("... and \(found.count - EncountersPanel.MOST_PROBLEMS) more", .muted) : nil)
   }

   private func entry_list(_ can_change: Bool) -> Node
   {
      let entries = chosen.map { EncounterEdits.resolved(world, $0).entries } ?? []
      let shares = EncounterEdits.shares(entries, active)

      // Species the battle data doesn't have stay in the list, so an entry shows its own.
      let species = found_species.value?.names ?? []
      let offered = species.isEmpty ? [] : (species + entries.map { $0["species"].words }).distinct()

      let columns = EncountersPanel.COLUMNS.map { title, field -> DataTable.Column in
         let is_number = ["levels", "weight"].contains(field)
         let input: DataTable.Input = !can_change || field.isEmpty ? .fixed
                                      : field == "species" && !offered.isEmpty ? .choice(offered) : .text
         return DataTable.Column(title, input, width: is_number ? EncountersPanel.NUMBER_WIDTH
                                                      : field.isEmpty ? EncountersPanel.SHARE_WIDTH : nil)
      }

      let rows = zip(entries, shares).map { entry, share in
         [entry["species"].words, EncounterEdits.text(levels: entry["levels"]), entry["weight"].words,
          entry.texts("requires").joined(separator: ", "), entry.texts("excludes").joined(separator: ", "),
          EncounterEdits.text(modifiers: entry["modifiers"]),
          String(format: "%.1f%%", share * EncountersPanel.PERCENT)].map { DataTable.Cell($0) }
      }

      return Node(.table(DataTable(columns, rows, selected: entry, select: { [weak self] in
         self?.entry = can_change ? $0 : nil
         self?.refresh()
      }, commit: { [weak self] row, column, text in
         self?.set_entry(row, EncountersPanel.COLUMNS[column], text.trimmed)
      }))).with(key: Key.ENTRIES, tip: EncountersPanel.ENTRIES_TIP, fills: true)
   }

   private func set_entry(_ row: Int, _ column: (title: String, field: String), _ text: String)
   {
      change_table(column.title)
      { file, table in
         let value: Json

         switch column.field
         {
            case "species":
               value = .string(text)

            case "levels":
               value = try EncounterEdits.levels(from: text)

            case "weight":
               guard let weight = Int(text) else
               {
                  throw DocumentError("a weight is a whole number, got \(JsonText.repr(text))")
               }

               value = .int(weight)

            case "modifiers":
               value = try EncounterEdits.modifiers(from: text)

            default:
               value = .strings(text.split(separator: ",").map { String($0).trimmed }.filter { !$0.isEmpty })
         }

         try EncounterEdits.set_entry(file, table, row, JsonObject([(column.field, value)]))
      }
   }

   private func add_entry()
   {
      guard let first = found_species.value?.names.first else
      {
         say("Name the world's battle data first (Battle data...): entries name its species")
         return
      }

      if change_table("Add entry", {
         self.entry = try EncounterEdits.add_entry($0, $1, species: first, levels: .int(EncountersPanel.NEW_LEVEL),
                                                   weight: .int(EncountersPanel.NEW_WEIGHT))
      })
      {
         refresh()
      }
   }

   private func remove_entry()
   {
      if let entry
      {
         change_table("Remove entry") { try EncounterEdits.remove_entry($0, $1, entry) }
      }
   }

   private func move_entry(by delta: Int)
   {
      if let entry, change_table("Move entry", { self.entry = try EncounterEdits.move_entry($0, $1, entry, by: delta) })
      {
         refresh()
      }
   }

   // -- problems -----------------------------------------------------------------------------------------------------

   /// The problems of the map shown, or of the shared tables.
   private var problems: [String]
   {
      let name = shows_shared ? nil : map_name
      let state = "\(name ?? EncountersPanel.SHARED)|\(world.state)"

      if checked?.state != state
      {
         checked = (state, EncounterEdits.error(world, map: name))
      }

      let error = checked?.error.map { ["error: \($0)"] } ?? []
      return error + (name.map { EncounterEdits.problems(world, map: $0) } ?? EncounterEdits.shared_problems(world))
   }
}
