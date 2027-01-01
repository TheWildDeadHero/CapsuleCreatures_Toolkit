/// The pools a battler spends or loses, in the order they are paid (Structure > Resources).
final class ResourcesPanel: RowsPanel
{
   private enum Column: String, TableColumn
   {
      case index, name, label, scope, stat, base, max, raises, persist, empty, regen, payers

      var title: String
      {
         switch self
         {
            case .index: return "#"
            case .stat: return "Stat (max)"
            case .base: return "Base field"
            case .max: return "Max formula"
            case .payers: return "Paid by"
            default: return rawValue.capitalized
         }
      }

      var input: DataTable.Input
      {
         switch self
         {
            case .index, .payers: return .fixed
            case .name, .label, .base, .regen: return .text
            default: return .choice([])
         }
      }
   }

   /// What stands for nothing, and for a pool that is full again at the start of every battle.
   private static let NOTHING = "-"
   private static let REFILL = "(refill each battle)"

   override var id: String { "resources" }
   override var title: String { "Resources" }

   override var note: String
   {
      return "Resources are the pools a battler spends or loses, paid in this order. A battler resource has one pool " +
             "per battler (its maximum is a stat); a move resource one per move slot (each move states its base " +
             "field; the maximum is a named formula of (base, raises), or the base). A persist role keeps the pool " +
             "in the record between battles; without one it is refilled at the start of every battle. Exactly one " +
             "resource faints its battler when empty: the hit points. Moves pay their cost (Content > Moves; default " +
             "1 of every move resource)."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      return NamedRows(self, word: "resource", names: { ResourceEdits.names(project) }, .init(
         remove: { try ResourceEdits.remove(project, $0) },
         rename: { [weak self] in try self?.rename($0, to: $1) },
         move: { try ResourceEdits.move(project, $0, by: $1) }))
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private func budget() throws -> (text: String, is_over: Bool)
   {
      let counts = try ResourceEdits.budget(project, targets: project.targets())
      let (formulas, most) = (ResourceEdits.formula_count(project), BattleResources.MAX_FORMULAS)
      let parts = counts.map {
         "\($0.battler)/\($0.most_battler) battler, \($0.move)/\($0.most_move) move (\($0.target))"
      }
      let is_over = counts.contains { $0.battler > $0.most_battler || $0.move > $0.most_move }
      return ((parts + ["\(formulas)/\(most) formulas"]).joined(separator: "; "), is_over || formulas > most)
   }

   override func content() -> [Node]
   {
      let shown = ResourceEdits.rows(project)
      let formulas = ResourceEdits.formula_choices(project)
      let add = [(ResourceEdits.BATTLER, "Add a battler resource (one pool per battler; its maximum is a stat)"),
                 (ResourceEdits.MOVE, "Add a move resource (one pool per move slot; every move gets its base field)")]
         .map { scope, tip in
            Node.button("Add \(scope)…") { [weak self] in self?.add(scope) }.with(tip: tip)
         }

      return [
         StructurePanel.budget_line(budget),
         table(shown, { [project] in ResourcesPanel.cell(project, $0, $1, formulas) },
               commit: { [weak self] in self?.enter($0.name ?? "", $1, $2.trimmed) }),
         .row(.row(add),
              rows.buttons(.init(remove: "Remove the selected one (no move cost or effect logic may name it)",
                                 rename: "Rename it; costs and logic follow",
                                 up: "Earlier in the payment order", down: "Later in the payment order"))),
         shown.first { $0.name == rows.picked }.map { regen($0, formulas) },
      ].compactMap { $0 }
   }

   private static var regen_tip: String
   {
      let range = ResourceEdits.REGEN_RANGE
      return "A whole number from \(range.lowerBound) to \(range.upperBound) or a named formula of (value, max); " +
             "none: no regen"
   }

   /// The picked resource's regeneration: a number, or one of the formulas.
   private func regen(_ row: ResourceEdits.Row, _ formulas: [String]) -> Node
   {
      let name = row.name ?? ""
      return .text("\(name) regenerates each turn", row.regen.is_null ? "" : row.regen.words, names: formulas,
                   placeholder: "nothing") { [weak self] in self?.enter(name, .regen, $0.trimmed) }
         .with(tip: ResourcesPanel.regen_tip)
   }

   private static func cell(_ project: BattleProject, _ row: ResourceEdits.Row, _ column: Column,
                            _ formulas: [String]) -> DataTable.Cell
   {
      let is_battler = row.scope == ResourceEdits.BATTLER
      let scope = row.scope ?? ""
      let roles = { ResourceEdits.role_choices(project, scope, current: row.name) }

      switch column
      {
         case .index: return .init("\(row.index)")
         case .name: return .init(row.name ?? "")
         case .label: return .init(row.label ?? "")
         case .scope: return .init(scope, enabled: true, options: BattleResources.SCOPES)
         case .base: return .init(row.base ?? "", enabled: row.scope == ResourceEdits.MOVE)
         case .max: return .init(row.max ?? NOTHING, enabled: !is_battler, options: [NOTHING] + formulas)
         case .raises: return .init(row.raises ?? NOTHING, enabled: !is_battler, options: [NOTHING] + roles())
         case .persist: return .init(row.persist ?? REFILL, enabled: true, options: [REFILL] + roles())
         case .empty: return .init(row.empty ?? "", enabled: is_battler, options: BattleResources.EMPTY_RULES)
         case .payers: return .init("\(row.payers) move(s)")

         case .stat:
            return .init(is_battler ? row.stat ?? "" : NOTHING, enabled: is_battler, options: project.stat_names)

         case .regen:
            return .init(row.regen.is_null ? NOTHING : row.regen.words, enabled: true, tip: regen_tip)
      }
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enter(_ name: String, _ column: Column, _ text: String)
   {
      switch column
      {
         case .name:
            rows.rename(name, to: text)

         case .scope:
            change("Resource scope") { _ = try ResourceEdits.set_scope(project, name, text) }

         default:
            let is_nothing = [ResourcesPanel.NOTHING, ResourcesPanel.REFILL, ""].contains(text)
            change("Resource \(column.rawValue)")
            {
               try ResourceEdits.set(project, name, column.rawValue, is_nothing ? .null : .string(text))
            }
      }
   }

   private func add(_ scope: String)
   {
      if let name = ask("Add \(scope) resource", "Name (lower case):")
      {
         rows.add(name) { _ = try ResourceEdits.add(project, $0, scope, at: $1) }
      }
   }

   /// Renames a resource, and says which bench scenarios name it: they follow.
   private func rename(_ old: String, to new: String) throws
   {
      let scenarios = ScenarioUses.of_resource(project, old)
      try ResourceEdits.rename(project, old, to: new)

      if !scenarios.isEmpty
      {
         say("bench scenarios follow the rename: \(BattleChecks.listed(scenarios))")
      }
   }
}
