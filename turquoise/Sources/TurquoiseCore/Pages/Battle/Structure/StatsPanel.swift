/// The stats with their flags, and how many of them each platform takes (Structure > Stats).
final class StatsPanel: RowsPanel
{
   private enum Column: String, TableColumn
   {
      case name, label, short, formula, pool, order, odds, stage, trait, transfer, stage_index

      var title: String
      {
         switch self
         {
            case .transfer: return "Transfer key"
            case .stage_index: return "Stage #"
            default: return rawValue.capitalized
         }
      }

      var input: DataTable.Input
      {
         switch self
         {
            case .stage_index: return .fixed
            case .formula: return .choice([])
            case .pool, .order, .odds, .stage, .trait: return .check
            default: return .text
         }
      }
   }

   override var id: String { "stats" }
   override var title: String { "Stats" }

   override var note: String
   {
      return "A stat's position is its record and engine index. Exactly one stat is the pool (hit points) and " +
             "one the order stat (turn order, escape); at most one is the odds stat (the effect_odds pipeline's " +
             "user_stat / target_stat). A renamed stat keeps its old name as its transfer key, so creatures " +
             "moved between games still match. Stage gives the stat a stage (its range and table: Structure > " +
             "Stages)."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      return NamedRows(self, word: self.word("stat"), names: { project.stat_names }, .init(
         remove: { try StatEdits.remove(project, $0) },
         rename: { _ = try StatEdits.rename(project, $0, to: $1) },
         move: { try StatEdits.move(project, $0, by: $1) }))
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private var budget: Node
   {
      let counts = (try? StatEdits.budget(project, targets: build_targets)) ?? []
      let heading = Node.label("\(word("stat", many: true)) per target:")

      return .row([heading] + counts.map { target, used, most in
         StructurePanel.budget_line("\(used)/\(most) \(target.uppercased())", is_over: used > most)
            .with(tip: "\(used) stats; the engine takes at most \(most) on \(target)")
      })
   }

   private var problems: Node?
   {
      let found = (try? StatEdits.limit_problems(project, targets: build_targets)) ?? []
      let all = found + [targets_problem].compactMap { $0 }
      return all.isEmpty ? nil : .label(all.joined(separator: "\n"), .error)
   }

   override func content() -> [Node]
   {
      let formulas = RulesetFormulas.stat_formulas(project)

      return [
         budget,
         problems,
         table(StatEdits.rows(project), { StatsPanel.cell($0, $1, formulas) },
               commit: { [weak self] in self?.enter($0, $1, $2.trimmed) }),
         rows.buttons(.init(add: "Add a stat after the selected one (every species gets a base value for it)",
                            remove: "Remove the selected stat and its base values",
                            rename: "Rename the selected stat and what names it",
                            up: "Earlier in the record (lower engine index)",
                            down: "Later in the record (higher engine index)"), add: { [weak self] in self?.add() }),
      ].compactMap { $0 }
   }

   private static func cell(_ row: StatEdits.Row, _ column: Column, _ formulas: [String]) -> DataTable.Cell
   {
      switch column
      {
         case .name: return .init(row.name ?? "")
         case .label: return .init(row.label ?? "")
         case .short: return .init(row.short ?? "")
         case .formula: return .init(row.formula ?? "", enabled: true, options: formulas)
         case .pool: return .init(ticked: row.pool)
         case .order: return .init(ticked: row.order)
         case .odds: return .init(ticked: row.odds)
         case .stage: return .init(ticked: row.stage)
         case .trait: return .init(ticked: row.trait)
         case .stage_index: return .init(row.stage_index.map(String.init) ?? "")

         case .transfer:
            let is_default = row.transfer == row.name
            return .init(row.transfer ?? "", is_default ? .muted : .normal, enabled: true,
                         tip: is_default ? "The default: the stat's name" : nil)
      }
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enter(_ row: StatEdits.Row, _ column: Column, _ text: String)
   {
      guard let name = row.name else
      {
         return
      }

      switch column
      {
         case .name:
            rows.rename(name, to: text)

         case .label where text.isEmpty:
            say("A label can't be empty.")
            refresh()

         case .pool, .order, .odds, .stage, .trait:
            set(name, column, .bool(text == DataTable.TICKED))

         default:
            set(name, column, text.isEmpty ? .null : .string(text))
      }
   }

   private func set(_ name: String, _ column: Column, _ value: Json)
   {
      change("Stat \(column.rawValue)") { try StatEdits.set(project, name, column.rawValue, value) }
   }

   private func add()
   {
      let targets = build_targets
      rows.ask_to_add("Name (lower-case):") { _ = try StatEdits.add(project, $0, at: $1, targets: targets) }
   }
}
