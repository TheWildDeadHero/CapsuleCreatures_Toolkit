/// The stages in the order of their indices, and the table of the picked one with what it does (Structure > Stages).
final class StagesPanel: RowsPanel
{
   private enum Column: String, TableColumn
   {
      case index = "#", name = "Name", label = "Label", kind = "Kind", stat = "Stat", low = "Lowest", high = "Highest"
      case mode = "Scales by", formula = "Formula"

      var title: String { rawValue }

      var input: DataTable.Input
      {
         switch self
         {
            case .index, .kind: return .fixed
            case .name, .label: return .text
            default: return .choice([])
         }
      }
   }

   private static let LIMIT = RulesetLanguage.STAGE_LIMIT
   private static let LOWEST = (-LIMIT...0).map(String.init)
   private static let HIGHEST = (0...LIMIT).map(String.init)

   private lazy var entries = StageEntriesBox(self)

   override var id: String { "stages" }
   override var title: String { "Stages" }

   override var note: String
   {
      return "A stage's place is its index. Effect code names it (stage target atk -1); its label is the in-game " +
             "text. A table holds one entry per stage value from the lowest (multipliers num/den, odds n/m for the " +
             "crit stage); a formula is a named ruleset formula of (value, stage); neither scales by x1."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      return NamedRows(self, word: "stage", names: { StageEdits.names(project) }, .init(
         remove: { try StageEdits.remove(project, $0) },
         rename: { _ = try StageEdits.rename(project, $0, to: $1) },
         move: { try StageEdits.move(project, $0, by: $1) }))
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func content() -> [Node]
   {
      let shown = StageEdits.rows(project)
      let stats = StatEdits.rows(project).filter { !$0.pool }.compactMap(\.name)
      let formulas = StageEdits.formula_choices(project)
      let list = Node.column(
         table(shown, { StagesPanel.cell($0, $1, stats, formulas) },
               commit: { [weak self] in self?.enter($0, $1, $2.trimmed) }),
         rows.buttons(.init(add: "Add a stage (x1; a crit stage never hits)",
                            remove: "Remove the selected stage (no logic may name it)",
                            rename: "Rename the selected stage; logic follows", up: "Lower index",
                            down: "Higher index"), add: { [weak self] in self?.add() }))

      return [
         budget(shown.count),
         .split(is_horizontal: false, list.with(fills: true),
                entries.view(rows.row.map { shown[$0] }).with(fills: true)).with(fills: true),
      ]
   }

   private func budget(_ count: Int) -> Node
   {
      let limits = build_targets.map { (target: $0, most: (try? StageEdits.max_stages([$0])) ?? 0) }
      let parts = limits.map { "\(count)/\($0.most) \($0.target.uppercased())" }
      return StructurePanel.budget_line("Stages per target: \(parts.joined(separator: ", "))",
                                        is_over: limits.contains { count > $0.most })
   }

   private static func cell(_ row: StageEdits.Row, _ column: Column, _ stats: [String],
                            _ formulas: [String]) -> DataTable.Cell
   {
      let takes_formula = row.kind != StageEdits.CRIT_KIND

      switch column
      {
         case .index: return .init("\(row.index)")
         case .name: return .init(row.name ?? "")
         case .kind: return .init(row.kind ?? "")
         case .low: return .init("\(row.range?.first ?? 0)", enabled: true, options: LOWEST)
         case .high: return .init("\(row.range?.last ?? 0)", enabled: true, options: HIGHEST)

         case .label:
            return .init(row.label ?? "", row.labelled ? .normal : .muted, enabled: true,
                         tip: row.labelled ? nil : "The default: the stat's label, else the name (type one to set it)")

         case .stat:
            return .init(row.stat ?? "", enabled: row.kind == StageEdits.STAT_KIND, options: stats)

         case .mode:
            // The critical stage takes odds, never a formula.
            let modes = StageEdits.Mode.allCases.filter { takes_formula || $0 != .formula }
            return .init(row.mode.rawValue, enabled: true, options: modes.map(\.rawValue))

         case .formula:
            return .init(row.formula ?? Node.NO_CHOICE, enabled: takes_formula, options: [Node.NO_CHOICE] + formulas)
      }
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enter(_ row: StageEdits.Row, _ column: Column, _ text: String)
   {
      guard let name = row.name else
      {
         return
      }

      let range = row.range ?? [0, 0]

      switch column
      {
         case .index, .kind: break
         case .name: rows.rename(name, to: text)
         case .label: set(name, "label", text.isEmpty ? .null : .string(text))
         case .stat: set(name, "stat", .string(text))
         case .low: set(name, "range", .integers([Int(text) ?? range[0], range[1]]))
         case .high: set(name, "range", .integers([range[0], Int(text) ?? range[1]]))
         case .mode: StageEdits.Mode(rawValue: text).map { pick_mode(name, $0) }
         case .formula: text == Node.NO_CHOICE ? scale(name, .none) : scale(name, .formula, text)
      }
   }

   private func set(_ name: String, _ key: String, _ value: Json)
   {
      change("Stage \(key)") { try StageEdits.set(project, name, key, value) }
   }

   private func pick_mode(_ name: String, _ mode: StageEdits.Mode)
   {
      guard mode == .formula else
      {
         scale(name, mode)
         return
      }

      guard let first = StageEdits.formula_choices(project).first else
      {
         say("The ruleset has no named formula of two arguments (value, stage).")
         refresh()
         return
      }

      scale(name, mode, first)
   }

   private func scale(_ name: String, _ mode: StageEdits.Mode, _ formula: String? = nil)
   {
      let choices = StageEdits.formula_choices(project)
      change("Stage scaling") { try StageEdits.set_mode(project, name, mode, formula: formula, choices: choices) }
   }

   private func add()
   {
      guard let kind = ask("Add stage", "Kind:", among: BattleStats.STAGE_KINDS) else
      {
         return
      }

      var stat: String?

      if kind == StageEdits.STAT_KIND
      {
         let free = StatEdits.rows(project).filter { !$0.pool && !$0.stage }.compactMap(\.name)

         guard !free.isEmpty else
         {
            say("Every stat but the pool stat has a stage already.")
            return
         }

         stat = ask("Add stage", "Stat:", among: free)

         guard stat != nil else
         {
            return
         }
      }

      let (place, targets) = (rows.next_place, build_targets)
      var added = 0

      if change("Add stage", { added = try StageEdits.add(project, kind, stat: stat, at: place, targets: targets) })
      {
         rows.pick(row: added)
      }
   }
}
