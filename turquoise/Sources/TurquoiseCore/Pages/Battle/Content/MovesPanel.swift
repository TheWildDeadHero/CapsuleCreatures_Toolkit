/// Content > Moves: numbers, targets, flags and costs of the moves. What a move does is its effect code, edited on the
/// Effects page; only the points it changes are here too.
final class MovesPanel: EntryPanel
{
   /// The keys of the page's controls.
   enum Control
   {
      static let COSTS = "costs"

      static func base(_ resource: String) -> String { "base_\(resource)" }
      static func flag(_ name: String) -> String { "flag_\(name)" }
   }

   private static let ACCURACY_KEY = "accuracy"
   private static let FLAGS_KEY = "flags"

   private static let LOGIC_NOTE = "What the move does is its effect logic: its block in the battle's .ceffect " +
                                   "sources. Edit it in Logic > Effects."
   private static let FALLBACK_NOTE = "the fallback move (rules.fallback_move) pays nothing"
   private static let COST_NOTE = "a whole number (0: free) or a named formula of (value, max); empty: the default"

   private static let COST_COLUMN = 1
   private static let COST_TABLE_HEIGHT = 120.0

   private lazy var handlers = PointHandlerTable(self)

   override var id: String { "moves" }
   override var kind: String { "moves" }

   override func form(_ entry: JsonObject) -> Node
   {
      let name = picked ?? ""
      let set = { [weak self] (key: String) in { (value: Int) -> Void in self?.set_field(key, .int(value)) } }
      let priority = BattleMoves.MAX_PRIORITY
      let target = entry.get("target", missing: .string(BattleMoves.TARGETS[0]))

      return .column(
         .row(NameChoice.node(word("type"), project.names_of("types"), entry["type"]) { [weak self] in
                 self?.set_field("type", .optional($0))
              },
              NameChoice.node(word("category"), project.names_of("categories"),
                              CategoryEdits.category(project, of: entry)) { [weak self] in
                 self?.set_field("category", .optional($0))
              },
              .number("Power", entry.integer("power") ?? 0, 0...BattleChecks.U16_MAX, set("power"))),
         accuracy_row(entry),
         base_row(name),
         .row(.number("Priority", entry.integer("priority") ?? 0, -priority...priority, set("priority")),
              NameChoice.node("Target", BattleMoves.TARGETS, target) { [weak self] in
                 self?.set_field("target", .optional($0))
              },
              .number("Crit stage", entry.integer("crit_stage") ?? 0, 0...max(0, StageEdits.crit_max(project)),
                      set("crit_stage"))),
         flag_row(entry),
         cost_group(name),
         .row(.label(MovesPanel.LOGIC_NOTE, .muted),
              .button("Logic…") { [weak self] in self?.open_logic("move:\(name)") }
                 .with(tip: "Show the move's logic on Logic > Effects")),
         handlers.view(kind, name))
   }

   // -- its numbers ---------------------------------------------------------------------------------------------------

   /// A move whose accuracy is null never misses; one without it has the highest.
   private func accuracy_row(_ entry: JsonObject) -> Node
   {
      let given = entry.get(MovesPanel.ACCURACY_KEY, missing: .int(BattleChecks.PERCENT))
      let shown = given.integer ?? BattleChecks.PERCENT

      return .row(
         .number("Accuracy %", shown, 1...BattleChecks.PERCENT) { [weak self] in
            self?.set_field(MovesPanel.ACCURACY_KEY, .int($0))
         }.with(enabled: !given.is_null),
         .check("never misses", given.is_null) { [weak self] is_on in
            self?.set_field(MovesPanel.ACCURACY_KEY, is_on ? .null : .int(shown), label: "Accuracy", keep_null: true)
         })
   }

   /// The move's own number for each resource that belongs to moves, such as its uses.
   private func base_row(_ name: String) -> Node?
   {
      let bases = (try? MoveCosts.bases(project, name)) ?? []
      let most = BattleResources.STORAGE_MAX[ResourceEdits.MOVE] ?? 0

      guard !bases.isEmpty else
      {
         return nil
      }

      return .row([.label("Bases")] + bases.map { base in
         let resource = base.resource ?? "?"
         let tip = "the move's '\(base.field)' field: the base of the move resource '\(resource)'"
         return .number(resource, base.value.integer ?? 0, 0...most) { [weak self] in
            self?.set_field(base.field, .int($0), label: "Set \(resource) base")
         }.with(key: Control.base(resource), tip: tip)
      })
   }

   /// A box for each flag the data declares. Flags it doesn't declare stay, and the compiler names them.
   private func flag_row(_ entry: JsonObject) -> Node
   {
      let declared = FlagEdits.names(project, .move_flags)
      let given = entry.array(MovesPanel.FLAGS_KEY)?.items ?? []
      let held = Set(given.compactMap(\.text))
      let others = given.filter { flag in !(flag.text.map(declared.contains) ?? false) }

      guard !declared.isEmpty else
      {
         return .row(.label("Flags"), .label("none (Structure > Flags & tags)", .muted))
      }

      return .row([.label("Flags")] + declared.map { flag in
         .check(flag, held.contains(flag)) { [weak self] is_on in
            let chosen = declared.filter { $0 == flag ? is_on : held.contains($0) }
            self?.set_field(MovesPanel.FLAGS_KEY, .array(JsonArray(chosen.map(Json.string) + others)),
                            label: "Set flags")
         }.with(key: Control.flag(flag))
      })
   }

   // -- its cost ------------------------------------------------------------------------------------------------------

   /// What the move pays of each resource. The move a battler without uses left falls back to pays nothing.
   private func cost_group(_ name: String) -> Node
   {
      let rows = (try? MoveCosts.rows(project, name)) ?? []
      let is_fallback = rows.contains(where: \.fallback)
      let cells = rows.map { row -> [DataTable.Cell] in
         let is_own = !row.default && !row.fallback
         var amount = DataTable.Cell(row.amount.words, is_own ? .normal : .muted)
         amount.tip = is_fallback ? MovesPanel.FALLBACK_NOTE : MovesPanel.COST_NOTE
         return [DataTable.Cell("\(row.resource ?? "?") (\(row.scope ?? "?"))"), amount,
                 DataTable.Cell(MovesPanel.origin(of: row), is_own ? .normal : .muted)]
      }
      let columns = [DataTable.Column("Resource"), DataTable.Column("Cost", is_fallback ? .fixed : .text),
                     DataTable.Column("From")]
      let table = DataTable(columns, cells, commit: { [weak self] row, _, text in
         self?.set_cost(name, rows[row], text.trimmed)
      })
      let formulas = ResourceEdits.formula_choices(project)
      let tip = "The move pays the engine's default: \(BattleResources.DEFAULT_COST) of every move resource"

      return .group("Cost", .column(
         Node(.table(table)).with(key: Control.COSTS, height: MovesPanel.COST_TABLE_HEIGHT),
         .label(is_fallback ? MovesPanel.FALLBACK_NOTE : MovesPanel.COST_NOTE, .muted),
         formulas.isEmpty || is_fallback ? nil : .label("Formulas: \(formulas.joined(separator: ", "))", .muted),
         .row(.button("Default cost") { [weak self] in self?.reset_cost(name) }
                 .with(tip: tip, enabled: !rows.allSatisfy(\.default)))))
   }

   private static func origin(of row: MoveCosts.Row) -> String
   {
      if row.fallback
      {
         return FALLBACK_NOTE
      }

      return !row.default ? "this move" : row.amount == .int(0) ? "default: pays nothing" : "default"
   }

   private func set_cost(_ name: String, _ row: MoveCosts.Row, _ text: String)
   {
      guard let resource = row.resource, row.amount.words != text, !(row.default && text.isEmpty) else
      {
         return
      }

      change("Set \(resource) cost")
      {
         try MoveCosts.set(project, name, resource, .optional(text.isEmpty ? nil : text))
      }
   }

   private func reset_cost(_ name: String)
   {
      change("Default cost") { _ = try MoveCosts.reset(project, name) }
   }
}
