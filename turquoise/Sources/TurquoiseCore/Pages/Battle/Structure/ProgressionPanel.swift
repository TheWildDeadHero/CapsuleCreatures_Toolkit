/// Progression: learning moves, sharing experience, the record's sizes and how a new record is filled.
final class ProgressionPanel: BattlePanel
{
   /// The words of the page's controls, and the keys of those without a word of their own.
   enum Label
   {
      static let MOVE_SLOTS = "Move slots"
      static let NEW_ROLE = "New entry for"
      static let ADD = "Add"
      static let REMOVE = "Remove"
      static let UP = "Up"
      static let DOWN = "Down"
      static let DEFAULT = "Engine default"
      static let ROLE = "Role"
      static let WAY = "Fills it with"
      static let LOWEST = "Random from"
      static let HIGHEST = "to"
      static let ORDER = "Draw order"
      static let CONSTANT = "Constant"
      static let RANGE = "Derived range"
      static let APPLY = "Apply expression"
      static let SPECIES = "Species"
      static let ELEMENT = "Element"
      static let RUN = "Run"

      /// The generation table, the derived expression and the table of the preview's inputs.
      static let ENTRIES = "generation"
      static let EXPRESSION = "derived"
      static let INPUTS = "inputs"
   }

   static let DEFAULT_ORDER = "(engine default)"
   static let NO_SPECIES = "(none)"

   /// Most elements a role holds.
   static let MAX_ELEMENT = 255

   private static let TABLE_HEIGHT = 260.0

   /// The settings of each policy with their labels.
   private static let POLICIES: [(title: String, settings: [(key: String, label: String)])] =
   [
      ("Learning moves", [("learn.on_full", "No free move slot"), ("learn.default_moves", "Starting moves")]),
      ("Experience", [("exp_policy.share", "Shared by"), ("exp_policy.receivers", "Received by"),
                      ("exp_policy.outsider", "Outsider bonus")])
   ]

   private static let COLUMNS = [DataTable.Column("#", width: 30), DataTable.Column("Role", width: 130),
                                 DataTable.Column("Fills it with", width: 260),
                                 DataTable.Column("Random draws", width: 110), DataTable.Column("Kind", width: 110),
                                 DataTable.Column("Problem")]

   /// The picked entry's place, and the role of a new one.
   var picked = 0
   private var new_role: String?

   /// The expression being typed.
   let expression = TypedExpression()

   /// The preview's inputs that were typed, its species and element, and what it gave.
   var inputs: [String: Int] = [:]
   var species = NO_SPECIES
   var element = 0
   var result = ""

   override var id: String { "progression" }
   override var title: String { "Progression" }
   override var group: BattleGroup { .structure }

   override func leave() { apply_typed() }

   override func view() -> Node
   {
      let rows = ProgressionEdits.rows(project)
      picked = min(max(picked, 0), max(rows.count - 1, 0))
      let shown = rows.indices.contains(picked) ? rows[picked] : nil

      return .column(
         .row([.column(.row(ProgressionPanel.POLICIES.map { .group($0, policy($1)) })),
               .group("Record (also on the Record page)", record)]),
         .split(is_horizontal: false,
                .column(.label("Generation of a new record, in random-draw order:"), state(rows), table(rows),
                        buttons(shown != nil)),
                .scroll(.row(.group("Selected entry", shown.map(entry_form) ?? .label("No entry.", .muted)),
                             .group("Preview of a derived entry", preview(shown)))).with(fills: true))
            .with(fills: true),
         compile_line)
   }

   // -- policies and sizes -------------------------------------------------------------------------------------------

   private func policy(_ settings: [(key: String, label: String)]) -> Node
   {
      return .column(settings.map { key, label in
         let parts = key.split(separator: ".").map(String.init)
         let setting = ProgressionEdits.policy(project, parts[0]).first { $0.name == parts[1] }
         let value = setting?.value.text

         return Node.choice(label, ProgressionEdits.CHOICES[key] ?? [], value) { [weak self] picked in
            if picked != value
            {
               self?.change("Progression")
               {
                  try self.map { try ProgressionEdits.set_policy($0.project, key, picked) }
               }
            }
         }.marked(default: setting?.is_default == true)
      })
   }

   private var record: Node
   {
      let (size, slots) = (RecordEdits.party_size(project), RecordEdits.move_slots(project))
      let targets: [String]
      let most: Int

      do
      {
         targets = try project.targets()
         most = try RecordEdits.max_party_size(targets)
      }
      catch
      {
         // The game's description names a platform nobody knows.
         return .label(words(for: error), .error)
      }

      return .column(
         .number("Creatures per \(word("party"))", size, 1...most)
         { [weak self] value in
            if value != size
            {
               self?.change("Party size")
               {
                  _ = try self.map { try RecordEdits.set_party_size($0.project, value, targets: targets) }
               }
            }
         },
         .number(Label.MOVE_SLOTS, slots, 1...RecordRoleTable.MAX_MOVE_SLOTS)
         { [weak self] value in
            if value != slots
            {
               self?.change(Label.MOVE_SLOTS)
               {
                  _ = try self.map { try RecordEdits.set_move_slots($0.project, value) }
               }
            }
         })
   }

   // -- the list -----------------------------------------------------------------------------------------------------

   private func state(_ rows: [ProgressionEdits.Row]) -> Node
   {
      return ProgressionEdits.is_default(project)
         ? .label("engine default (the manifest has no generation list)", .muted)
         : .label("\(rows.count)/\(BattleProgression.MAX_GENERATION) entries")
   }

   private func table(_ rows: [ProgressionEdits.Row]) -> Node
   {
      let style: TextStyle = ProgressionEdits.is_default(project) ? .muted : .normal

      let cells = rows.map { row in
         [DataTable.Cell(String(row.index), style), DataTable.Cell(row.role ?? "?", style),
          DataTable.Cell(row.source, style), DataTable.Cell(row.drawn, style), DataTable.Cell(row.kind ?? "", style),
          DataTable.Cell(row.error ?? "", .error)]
      }
      let table = DataTable(ProgressionPanel.COLUMNS, cells, selected: picked) { [weak self] in self?.show_entry($0) }

      return Node(.table(table)).with(key: Label.ENTRIES, fills: true, height: ProgressionPanel.TABLE_HEIGHT)
   }

   private func show_entry(_ index: Int)
   {
      if index != picked
      {
         apply_typed()
         picked = index
         result = ""
         refresh()
      }
   }

   private func buttons(_ has_entry: Bool) -> Node
   {
      let roles = ProgressionEdits.role_choices(project)
      new_role = BattlePanel.kept(new_role, in: roles)

      return .row(
         .choice(Label.NEW_ROLE, roles, new_role)
         { [weak self] in
            self?.new_role = $0
            self?.refresh()
         },
         .button(Label.ADD) { [weak self] in self?.add_entry() }
            .with(tip: "Add a random entry for the role after the selected one", enabled: new_role != nil),
         .button(Label.REMOVE) { [weak self] in self?.remove_entry() }
            .with(tip: "Remove the selected entry", enabled: has_entry),
         .button(Label.UP) { [weak self] in self?.move_entry(by: -1) }.with(tip: "Draw earlier", enabled: has_entry),
         .button(Label.DOWN) { [weak self] in self?.move_entry(by: 1) }.with(tip: "Draw later", enabled: has_entry),
         .button(Label.DEFAULT) { [weak self] in self?.reset() }.with(tip: "The engine's generation list"))
   }

   private func add_entry()
   {
      if let new_role
      {
         let place = ProgressionEdits.rows(project).isEmpty ? nil : picked + 1
         change("Add generation entry") { picked = try ProgressionEdits.add(project, new_role, at: place) }
      }
   }

   private func remove_entry()
   {
      expression.drop()
      change("Remove generation entry") { try ProgressionEdits.remove(project, picked) }
   }

   private func move_entry(by delta: Int)
   {
      change("Move generation entry")
      {
         if try ProgressionEdits.move(project, picked, to: picked + delta)
         {
            picked += delta
         }
      }
   }

   private func reset()
   {
      expression.drop()
      change("Engine generation") { _ = ProgressionEdits.reset(project) }
   }
}
