/// The conditions: statuses, volatiles, weathers and the conditions of a side or the whole field.
final class ConditionsPanel: BattlePanel
{
   /// The words of the page's buttons, and the keys of its lists and tables.
   enum Label
   {
      static let NEW = "New…"
      static let COPY = "Copy"
      static let RENAME = "Rename…"
      static let DELETE = "Delete"
      static let UP = "Up"
      static let DOWN = "Down"
      static let LOGIC = "Logic…"
      static let ADD_TEXT = "Add text…"
      static let REMOVE_TEXT = "Remove text"
      static let RECORDS = "records"
      static let TEXTS = "texts"
   }

   private static let LIST_WIDTH = 230.0

   private static let TAB_TITLES = ["status": "Statuses", "volatile": "Volatiles", "weather": "Weathers",
                                    "side_condition": "Side conditions", "field_condition": "Field conditions"]

   /// The kinds with a word of the game's own.
   private static let TERM_KINDS = ["status": "statuses", "weather": "weathers"]

   /// The kind in front, and the picked record of each.
   var kind = ConditionEdits.KINDS[0]
   private var picked: [String: String] = [:]

   /// The picked text's slot.
   var slot: String?

   private lazy var handlers = PointHandlerTable(self)

   override var id: String { "conditions" }
   override var title: String { "Conditions" }
   override var group: BattleGroup { .structure }

   /// A kind in words.
   var kind_word: String { kind.replacingOccurrences(of: "_", with: " ") }

   /// The picked record's name, or nil when there is none.
   var name: String?
   {
      let kept = BattlePanel.kept(picked[kind], in: (try? ConditionEdits.names(project, kind)) ?? [])
      picked[kind] = kept
      return kept
   }

   /// Picks a record by its name, or by its kind and name ("weather:NAME").
   override func pick(_ entry: String) -> Bool
   {
      let (given, name) = LogicOwners.split(entry)
      let kinds = given.map { [$0] } ?? ConditionEdits.KINDS

      guard let found = kinds.first(where: { (try? ConditionEdits.names(project, $0))?.contains(name) == true }) else
      {
         return false
      }

      show(found, name)
      return true
   }

   private func show(_ kind: String, _ name: String?)
   {
      self.kind = kind
      picked[kind] = name ?? picked[kind]
      slot = nil
      refresh()
   }

   /// The name of a kind's tab: the game's own word when it gives one.
   private func title(of kind: String) -> String
   {
      let concept = ConditionsPanel.TERM_KINDS[kind].flatMap { BattleWords.KIND_CONCEPTS[$0] }
      let is_named = concept.map { project.section("terms")?.has($0) == true } == true
      return is_named ? word(concept ?? "", many: true) : ConditionsPanel.TAB_TITLES[kind] ?? kind
   }

   override func view() -> Node
   {
      let tabs = ConditionEdits.KINDS.map { Tabs.Tab($0, title(of: $0)) }

      return .column(
         .label("A record keeps what the engine stores; its fields are templates the compiler turns into effect code " +
                "(the record's own logic: Logic…). Texts take the placeholders their kind allows and {@term} words.",
                .muted),
         budget,
         Node(.tabs(Tabs(tabs, selected: kind, content: records.with(key: kind))
         { [weak self] in
            self?.show($0, nil)
         })).with(fills: true),
         compile_line)
   }

   /// How much of the engine's room is used.
   private var budget: Node
   {
      return .row(ConditionEdits.budget(project).map { row in
         .label(row.text, row.used > row.most ? .error : .muted).with(tip: row.note.isEmpty ? row.label : row.note)
      })
   }

   private var records: Node
   {
      let names = (try? ConditionEdits.names(project, kind)) ?? []
      let name = name
      let has_record = name != nil
      let list = EntryList(names.map { ListEntry($0, $0) }, selected: name) { [weak self] picked in
         self.map { $0.show($0.kind, picked) }
      }

      let side = Node.column(
         Node(.list(list)).with(key: Label.RECORDS, fills: true),
         .row(.button(Label.NEW) { [weak self] in self?.add() }.with(tip: "Add a record"),
              .button(Label.COPY) { [weak self] in self?.copy() }
                 .with(tip: "Add a copy of the selected record", enabled: has_record),
              .button(Label.RENAME) { [weak self] in self?.rename() }
                 .with(tip: "Rename it; the effect logic follows", enabled: has_record)),
         .row(.button(Label.DELETE) { [weak self] in self?.remove() }
                 .with(tip: "Remove it (no effect logic may name it)", enabled: has_record),
              .button(Label.UP) { [weak self] in self?.move(by: -1) }
                 .with(tip: "A lower place in the engine", enabled: has_record),
              .button(Label.DOWN) { [weak self] in self?.move(by: 1) }
                 .with(tip: "A higher place in the engine", enabled: has_record)),
         .button(Label.LOGIC) { [weak self] in self?.show_logic() }
            .with(tip: "Show its effect logic on Logic > Effects", enabled: has_record))

      return .split(is_horizontal: true, side.with(width: ConditionsPanel.LIST_WIDTH),
                    .scroll(name.map(form) ?? .label("No \(kind_word) yet: New adds one.", .muted))
                       .with(key: name, fills: true))
   }

   private func form(_ name: String) -> Node
   {
      guard let record = try? ConditionEdits.record(project, kind, name) else
      {
         return .column()
      }

      let has_handlers = ConditionEdits.HANDLER_KINDS.contains(kind)
      let list = (try? ConditionEdits.list_key(kind)) ?? ""

      return .column(fields(record) + [.label("Texts"), texts(name)] +
                     (has_handlers ? [handlers.view(list, name)] : []) + [.label(users(name), .muted)])
   }

   private func users(_ name: String) -> String
   {
      let scenarios = ScenarioUses.of_condition(project, kind, name)
      let bench = scenarios.isEmpty ? "" : "\nBench scenarios: \(scenarios.joined(separator: ", "))"

      do
      {
         let users = try ConditionEdits.uses(project, kind, name)
         let shown = users.isEmpty ? "nothing (no effect logic yet)" : users.joined(separator: ", ")
         return "Named by: \(shown)\(bench)"
      }
      catch
      {
         return "Named by: unknown while a source does not parse (\(words(for: error)))\(bench)"
      }
   }

   private func show_logic()
   {
      if let name
      {
         open_logic("\(kind):\(name)")
      }
   }

   // -- the list -----------------------------------------------------------------------------------------------------

   private func add()
   {
      if let given = ask("New \(kind_word)")
      {
         add(given, copy_of: nil)
      }
   }

   private func copy()
   {
      if let name
      {
         add("\(name) copy", copy_of: name)
      }
   }

   /// Adds a record after the picked one.
   private func add(_ given: String, copy_of: String?)
   {
      let names = (try? ConditionEdits.names(project, kind)) ?? []
      let place = name.flatMap(names.firstIndex).map { $0 + 1 }

      change("New \(kind_word)")
      {
         try ConditionEdits.add(project, kind, given, copy_of: copy_of, at: place)
         picked[kind] = given.trimmed
         slot = nil
      }
   }

   private func rename()
   {
      if let name, let new = ask("Rename", "New name:", start: name), new != name
      {
         change("Rename \(kind_word)")
         {
            _ = try ConditionEdits.rename(project, kind, name, to: new)
            picked[kind] = new
         }
      }
   }

   private func remove()
   {
      if let name
      {
         change("Delete \(kind_word)") { try ConditionEdits.remove(project, kind, name) }
      }
   }

   private func move(by delta: Int)
   {
      if let name
      {
         change("Move \(kind_word)") { _ = try ConditionEdits.move(project, kind, name, by: delta) }
      }
   }
}
