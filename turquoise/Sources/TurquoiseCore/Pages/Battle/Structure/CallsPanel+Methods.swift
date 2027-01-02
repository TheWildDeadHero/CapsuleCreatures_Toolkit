// The call methods: who is reached how, and what a call changes.
extension CallsPanel
{
   /// The words of the controls for the changes and the preview, and the key of the changes' table.
   enum MethodLabel
   {
      static let ARRIVES = "An answered contact sets out and arrives"
      static let MOMENT = "When"
      static let ROLE = "Role"
      static let VALUE = "New value"
      static let ADD = "Add change"
      static let REMOVE = "Remove change"
      static let SPECIES = "A call to"
      static let LEVEL = "level"
      static let CHANGES = "changes"
   }

   private static let CHANGES_HEIGHT = 130.0
   private static let VALUE_COLUMN = 2
   private static let MAX_OUT_OF = Int(UInt16.max)

   /// What a call finds in the preview: this contact alone.
   private static let PREVIEW_PARTS = ["contacts": 1, "alike": 1]

   var methods: Node
   {
      let row = entry_row(.methods, may_add: !CallEdits.names(project, .lists).isEmpty)

      guard let name = picked[.methods], let method = try? CallValues.method(project, name) else
      {
         return row
      }

      return .column([row] + fields(name, method) + [
         .label("What a call writes into the contact's record"), changes(name), new_change(name, method),
         preview(name)])
   }

   private func set(_ name: String, _ key: CallValues.MethodKey, _ value: Json)
   {
      change("Set call method") { try CallValues.set_method(project, name, key, value) }
   }

   // -- values -------------------------------------------------------------------------------------------------------

   private func fields(_ name: String, _ method: CallValues.Method) -> [Node]
   {
      let is_incoming = method.direction == CallEdits.INCOMING

      return [
         text(name, .label, "Label", method.label),
         choice(name, .list, "List called", CallEdits.names(project, .lists), method.list),
         choice(name, .direction, "Direction", CallEdits.DIRECTIONS, method.direction),
         choice(name, .check, "Check (step effect)", CallEdits.step_choices(project), method.check)
            .with(enabled: is_incoming),
         text(name, .requires, "Condition", method.requires, "(always) or e.g. callee.level >= 10"),
         text(name, .odds, "Odds", method.odds, "(always) or e.g. 50 + calls"),
         number(name, .out_of, "Odds out of", method.out_of).with(enabled: !method.odds.isEmpty),
         text(name, .fee, "Fee", method.fee, "(free) or e.g. callee.level * 10", enabled: !is_incoming),
         .check(MethodLabel.ARRIVES, method.arrives) { [weak self] in self?.set(name, .arrives, .bool($0)) },
         text(name, .after, "Arrives after (steps)", method.after, "(at once) or e.g. 200", enabled: method.arrives),
         text(name, .arrive_odds, "Arrival odds", method.arrive_odds, "(always) or e.g. 90",
              enabled: method.arrives),
         number(name, .arrive_out_of, "Arrival odds out of", method.arrive_out_of)
            .with(enabled: method.arrives && !method.arrive_odds.isEmpty),
         text(name, .rest, "Rest (steps)", method.rest, "(none) or e.g. 100")]
   }

   private func text(_ name: String, _ key: CallValues.MethodKey, _ label: String, _ given: String,
                     _ hint: String = "", enabled: Bool = true) -> Node
   {
      return value(CallsPanel.key(.methods, label), label, given, hint: hint, enabled: enabled) { [weak self] in
         self?.set(name, key, .string($0))
      }
   }

   private func number(_ name: String, _ key: CallValues.MethodKey, _ label: String, _ value: Int) -> Node
   {
      return .number(label, value, 1...CallsPanel.MAX_OUT_OF) { [weak self] typed in
         if typed != value
         {
            self?.set(name, key, .int(typed))
         }
      }
   }

   private func choice(_ name: String, _ key: CallValues.MethodKey, _ label: String, _ names: [String],
                       _ value: String) -> Node
   {
      let shown = value.isEmpty || names.contains(value) ? names : names + [value]

      return .choice(label, shown, value) { [weak self] picked in
         if picked != value
         {
            self?.set(name, key, .string(picked))
         }
      }
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func changes(_ name: String) -> Node
   {
      let rows = (try? CallValues.changes(project, name)) ?? []
      change_row = change_row.flatMap { rows.indices.contains($0) ? $0 : nil }

      let cells = rows.map { [DataTable.Cell($0.moment), DataTable.Cell($0.role), DataTable.Cell($0.value)] }
      let columns = [DataTable.Column(MethodLabel.MOMENT), DataTable.Column(MethodLabel.ROLE),
                     DataTable.Column(MethodLabel.VALUE, .text)]
      let table = DataTable(columns, cells, selected: change_row,
                            select: { [weak self] in
                               self?.change_row = $0
                               self?.refresh()
                            },
                            commit: { [weak self] row, _, text in
                               self?.change("Value of a call's change")
                               {
                                  try self.map { try CallValues.set_change($0.project, name, row, .string(text)) }
                               }
                            })
      return Node(.table(table)).with(key: MethodLabel.CHANGES, height: CallsPanel.CHANGES_HEIGHT)
   }

   private func new_change(_ name: String, _ method: CallValues.Method) -> Node
   {
      let moments = CallEdits.MOMENTS.filter { method.arrives || !CallValues.ARRIVAL_MOMENTS.contains($0) }
      let roles = CallEdits.role_choices(project)
      moment = BattlePanel.kept(moment, in: moments)
      role = BattlePanel.kept(role, in: roles)

      return .column(
         .row(.choice(MethodLabel.MOMENT, moments, moment)
              { [weak self] in
                 self?.moment = $0
                 self?.refresh()
              }.with(enabled: role != nil),
              .choice(MethodLabel.ROLE, roles, role)
              { [weak self] in
                 self?.role = $0
                 self?.refresh()
              }.with(enabled: role != nil),
              .text(MethodLabel.VALUE, new_value, placeholder: "e.g. callee.ROLE + 1")
              { [weak self] in
                 self?.new_value = $0
                 self?.refresh()
              }.with(enabled: role != nil, fills: true)),
         .row(.button(MethodLabel.ADD) { [weak self] in self?.add_change(name) }
                 .with(tip: "Add this change", enabled: role != nil),
              .button(MethodLabel.REMOVE) { [weak self] in self?.remove_change(name) }
                 .with(tip: "Remove the selected change", enabled: change_row != nil)))
   }

   private func add_change(_ name: String)
   {
      if let moment, let role
      {
         change("Add change of a call")
         {
            try CallValues.add_change(project, name, moment, role, .string(new_value))
            new_value = ""
         }
      }
   }

   private func remove_change(_ name: String)
   {
      if let change_row
      {
         change("Remove change of a call") { try CallValues.remove_change(project, name, change_row) }
      }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   private func preview(_ name: String) -> Node
   {
      let all = project.names_of("species")
      species = BattlePanel.kept(species, in: all)

      return .column(
         .row(.choice(MethodLabel.SPECIES, all, species)
              { [weak self] in
                 self?.species = $0
                 self?.refresh()
              }.with(enabled: species != nil, fills: true),
              .number(MethodLabel.LEVEL, level, 1...CallsPanel.MAX_LEVEL)
              { [weak self] in
                 self?.level = $0
                 self?.refresh()
              }),
         .label(species.map { outcome(name, $0) } ?? ""))
   }

   private func outcome(_ name: String, _ species: String) -> String
   {
      let record = CallValues.test_record(project, species, level: level)
      let made = try? CallValues.preview(project, name, callee: record, caller: record,
                                         parts: CallsPanel.PREVIEW_PARTS)
      return made.map(\.text) ?? ""
   }
}
