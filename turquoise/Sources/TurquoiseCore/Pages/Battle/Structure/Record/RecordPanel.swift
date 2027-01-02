/// The creature record: its roles in order, the party's size and the move slots, and how the record fits the platforms
/// (Structure > Record).
final class RecordPanel: RowsPanel
{
   /// The keys of the page's controls besides the table of roles.
   enum RecordKey
   {
      static let TABS = "record_tabs"
   }

   /// What the boxes below the roles show.
   enum Box: String, CaseIterable
   {
      case custom, transfer_defaults, derived, transfer

      var title: String
      {
         switch self
         {
            case .custom: return "Custom role"
            case .transfer_defaults: return "Transfer defaults"
            case .derived: return "Derived preview"
            case .transfer: return "Transfer preview"
         }
      }
   }

   private static let ROLES_HEIGHT = 320.0

   private var box = Box.custom
   private let form = CustomRoleForm()
   private lazy var defaults = TransferDefaultsTable(self)
   private lazy var derived = DerivedPreviewBox(self)
   private lazy var transfer = TransferPreviewBox(self)

   /// The picked role nobody has added yet, or nil for the first.
   private var engine_role: String?

   override var id: String { "record" }
   override var title: String { "Record" }

   override var note: String
   {
      return "The creature record in order. Engine roles (grey) have fixed IDs; some let the layout choose their " +
             "width. Custom roles are fields the engine stores and scripts read and write; their ID is 0x80 + their " +
             "place among the custom roles. Untick Stored to compute a custom role on read from its derived or " +
             "constant generation entry (no record bits; its ID after the stored ones). Drag rows to reorder."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      let rows = NamedRows(self, word: "role", names: { RecordEdits.rows(project).map { $0.name ?? "" } }, .init(
         remove: { try RecordEdits.remove(project, $0) },
         rename: { _ = try RecordEdits.rename(project, $0, to: $1) },
         move: { try RecordEdits.move(project, $0, by: $1) }))

      rows.allow = { [weak self] step in
         switch step
         {
            case .remove(let name): return self?.confirm_scripts("Remove", name, changing: .remove) ?? false
            case .rename(let name): return self?.confirm_scripts("Rename", name) ?? false
            case .move: return true
         }
      }
      return rows
   }

   private var picked_role: RecordEdits.Row?
   {
      return rows.row.map { RecordEdits.rows(project)[$0] }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func content() -> [Node]
   {
      return [settings] + budget +
             [.split(is_horizontal: false, .column(roles, role_buttons).with(height: RecordPanel.ROLES_HEIGHT),
                     boxes.with(fills: true)).with(fills: true)]
   }

   private var settings: Node
   {
      let targets = build_targets
      let (size, slots) = (RecordEdits.party_size(project), RecordEdits.move_slots(project))
      let most = (try? RecordEdits.max_party_size(targets)) ?? size
      let most_slots = RecordRoleTable.MAX_MOVE_SLOTS

      return .row(
         // A size above the platforms' limit is shown all the same.
         .number("Creatures per \(word("party"))", size, 1...max(most, size)) { [weak self] in
            self?.set_party_size($0)
         }.with(tip: "At most \(most) on \(BattleChecks.listed(targets))"),
         .number("Move slots", slots, 1...max(most_slots, slots)) { [weak self] in self?.set_move_slots($0) }
            .with(tip: "At most \(most_slots) (the engine's)"))
   }

   /// The record's bytes for each platform, its hash, and what is wrong with it.
   private var budget: [Node]
   {
      let report: RecordEdits.Report

      do
      {
         report = try RecordEdits.report(project, targets: build_targets)
      }
      catch
      {
         return [.label(words(for: error), .error)]
      }

      let bars = report.budgets.map { budget in
         StructurePanel.budget_line("\(budget.used)/\(budget.most) B \(budget.target.uppercased())",
                                    is_over: budget.used > budget.most)
            .with(tip: "\(budget.used) record bytes; the engine stores at most \(budget.most) on \(budget.target)")
      }
      let problems = report.problems + [report.error, targets_problem].compactMap { $0 }

      return [.row([.label("Record bytes per target:")] + bars),
              .label(RecordPanel.hash_line(report)),
              report.hash_changed ? .label("The layout hash differs from the saved file's " +
                                           "(\(RecordEdits.hash_text(report.saved_hash))): old saves won't load with " +
                                           "this layout.", .error) : nil,
              problems.isEmpty ? nil : .label(problems.joined(separator: "\n"), .error)].compactMap { $0 }
   }

   private static func hash_line(_ report: RecordEdits.Report) -> String
   {
      guard let hash = report.hash, let bytes = report.bytes, let bits = report.bits else
      {
         return "Layout hash: ? (the layout does not compile)"
      }

      return "Layout hash \(RecordEdits.hash_text(hash)) · \(bytes) bytes (\(bits) bits used)"
   }

   private var roles: Node
   {
      let layout = try? project.compiled_layout()

      return table(RecordEdits.rows(project), { RoleCells.cell($0, $1, layout) },
                   commit: { [weak self] in self?.enter($0, $1, $2.trimmed) }) { table in
         table.reorder = { [weak self] in self?.drag($0, to: $1) }
      }
   }

   private var role_buttons: Node
   {
      let free = RecordEdits.free_engine_roles(project)
      let chosen = BattlePanel.kept(engine_role, in: free)

      return .row(
         .choice("Engine role", free, chosen) { [weak self] in
            self?.engine_role = $0
            self?.refresh()
         },
         .button("Add") { [weak self] in self?.add_engine_role(chosen) }
            .with(tip: "Add the engine role after the selected role", enabled: chosen != nil),
         rows.buttons(.init(remove: "Remove the selected role from the record", up: "Earlier in the record",
                            down: "Later in the record")))
   }

   private var boxes: Node
   {
      let content: Node

      switch box
      {
         case .custom:
            content = custom_form

         case .transfer_defaults:
            content = defaults.view()

         case .derived:
            content = derived.view()

         case .transfer:
            content = transfer.view()
      }

      let tabs = Box.allCases.map { Tabs.Tab($0.rawValue, $0.title) }
      return Node(.tabs(Tabs(tabs, selected: box.rawValue, content: content.with(key: box.rawValue)) { [weak self] in
         self?.box = Box(rawValue: $0) ?? .custom
         self?.refresh()
      })).with(key: RecordKey.TABS)
   }

   private var custom_form: Node
   {
      let picked = picked_role
      let is_custom = picked?.kind == .custom
      form.fill(from: is_custom ? picked : nil)

      return .column(
         form.view { [weak self] in self?.refresh() },
         .row(.button("Add custom role") { [weak self] in self?.add_custom_role() }
                 .with(tip: "Add a custom role with these values after the selected role"),
              .button("Apply to selected") { [weak self] in self?.apply_form() }
                 .with(tip: "Rename the selected custom role and set its width, count and default (one undo step)",
                       enabled: is_custom)))
   }

   // -- the scripts' uses --------------------------------------------------------------------------------------------

   /// Asks before a change that the game's field scripts would no longer compile after.
   private func confirm_scripts(_ what: String, _ name: String, changing change: RecordEdits.Change = .none) -> Bool
   {
      let users = RecordEdits.script_users(project, name, changing: change)

      guard !users.isEmpty else
      {
         return true
      }

      let most = BattleEditing.REFERENCES_SHOWN
      let shown = users.prefix(most).joined(separator: "\n") + (users.count > most ? "\n..." : "")
      return host.confirm("\(what) role", "Field scripts use the role \(JsonText.repr(name)); they will no longer " +
                                          "compile:\n\n\(shown)\n\n\(what) it anyway?", action: what)
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enter(_ row: RecordEdits.Row, _ column: RoleCells.Column, _ text: String)
   {
      guard let name = row.name else
      {
         return
      }

      switch column
      {
         case .name:
            rows.rename(name, to: text)

         case .stored:
            set_stored(name, text == DataTable.TICKED)

         default:
            guard let value = CustomRoleForm.number(text) else
            {
               say("\(column.rawValue): a whole number")
               refresh()
               return
            }

            change("Role \(column.rawValue)") { _ = try RecordEdits.set(project, name, column.rawValue, value) }
      }
   }

   private func set_stored(_ name: String, _ is_stored: Bool)
   {
      guard confirm_scripts(is_stored ? "Store" : "Unstore", name, changing: is_stored ? .store : .remove) else
      {
         refresh()
         return
      }

      rows.pick(name)
      change("Role stored") { _ = try RecordEdits.set_stored(project, name, is_stored) }
   }

   private func drag(_ from: Int, to place: Int)
   {
      let names = rows.names()

      if names.indices.contains(from),
         change("Move role", { _ = try RecordEdits.move(project, names[from], to: place) })
      {
         rows.pick(names[from])
      }
   }

   private func add_engine_role(_ name: String?)
   {
      if let name
      {
         rows.add(name) { _ = try RecordEdits.add_engine_role(project, $0, at: $1) }
      }
   }

   private func add_custom_role()
   {
      guard let value = form.default_value else
      {
         return say(CustomRoleForm.NO_NUMBER)
      }

      rows.add(form.name.trimmed, label: "Add custom role") {
         _ = try RecordEdits.add_custom_role(project, $0, width: form.width, count: form.stated_count,
                                             default: value.integer, at: $1)
      }
   }

   /// Writes the form to the picked role.
   private func apply_form()
   {
      guard let old = picked_role, old.kind == .custom, let name = old.name else
      {
         return
      }

      guard let value = form.default_value else
      {
         return say(CustomRoleForm.NO_NUMBER)
      }

      let (new, width, count) = (form.name.trimmed, form.width, form.stated_count)

      guard new == name || confirm_scripts("Rename", name) else
      {
         return
      }

      let is_done = change("Edit custom role") {
         if new != name
         {
            _ = try RecordEdits.rename(project, name, to: new)
         }

         // The default goes last: it must fit the new width.
         _ = try RecordEdits.set(project, new, RoleCells.Column.width_bits.rawValue, .int(width))
         _ = try RecordEdits.set(project, new, RoleCells.Column.count.rawValue, .optional(count))
         _ = try RecordEdits.set(project, new, RoleCells.Column.default_value.rawValue, value)
      }

      if is_done
      {
         rows.pick(new)
      }
   }

   private func set_party_size(_ size: Int)
   {
      if size != RecordEdits.party_size(project)
      {
         let targets = build_targets
         change("Party size") { _ = try RecordEdits.set_party_size(project, size, targets: targets) }
      }
   }

   private func set_move_slots(_ slots: Int)
   {
      if slots != RecordEdits.move_slots(project)
      {
         change("Move slots") { _ = try RecordEdits.set_move_slots(project, slots) }
      }
   }
}
