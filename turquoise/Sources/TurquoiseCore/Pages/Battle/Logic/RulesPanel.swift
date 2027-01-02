/// The Formulas page: the ruleset's formulas and the stats' with the values they can have, and a place to try one.
///
/// A name a formula doesn't know is marked in the field below the table. When the ruleset doesn't compile, the row the
/// engine's message names tells it.
final class RulesPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let FORMULAS = "formulas"
      static let EXPRESSION = "expression"
      static let FORMULA = "Try"
      static let RESULT = "result"
   }

   private enum Column
   {
      static let EXPRESSION = 1
      static let LOWEST = 2
      static let HIGHEST = 3
   }

   private static let NAME_WIDTH = 170.0
   private static let NUMBER_WIDTH = 80.0
   private static let ANALYSED_WIDTH = 190.0

   /// The values an input without limits of its own may be tried with, and what an input starts at.
   private static let ANY_INPUT = 0...9999
   private static let FIRST_VALUE = 50

   private static let ERROR_TEXT = "error (see its tip)"
   private static let NOTE = "Formulas are integer expressions (see the engine's ruleset_compiler.py). The engine " +
                             "refuses any formula that could overflow or divide by zero."

   private let fields = ExpressionFields()

   /// The row picked in the table, and the formula to try, by name.
   private var picked: String?
   private var tried: String?

   /// The values to try with, and the formula and limits they were made for.
   private var values: [String: Int] = [:]
   private var values_for = ""

   /// The last result, and the ruleset's revision it was worked out in.
   private var result: (revision: Int, text: String)?

   required init(_ project: BattleProject)
   {
      super.init(project)
      fields.on_typed = { [weak self] in self?.refresh() }
   }

   override var id: String { "rules" }
   override var title: String { "Formulas" }
   override var group: BattleGroup { .logic }

   override func pick(_ entry: String) -> Bool
   {
      guard RulesetFormulas.slots(project).contains(entry) else
      {
         return false
      }

      select(entry)
      return true
   }

   override func leave() { fields.finish() }

   private func select(_ slot: String)
   {
      fields.finish()
      fields.clear()
      picked = slot
      refresh()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let slots = RulesetFormulas.slots(project)
      let (_, problem) = RulesetFormulas.report(project)
      picked = BattlePanel.kept(picked, in: slots)
      tried = BattlePanel.kept(tried, in: slots)

      return .column(.label(RulesPanel.NOTE, .muted), table(slots).with(fills: true), picked.map(editor),
                     tried.map { trial(slots, $0) },
                     problem.map { .label("Ruleset: \($0)", .error) } ?? compile_line)
   }

   /// The formula a problem of the ruleset names, or nil. The engine's words hold "...: NAME: ..." or
   /// "stat_formulas.NAME".
   static func wrong_slot(_ problem: String?, _ slots: [String]) -> String?
   {
      guard let problem else
      {
         return nil
      }

      return slots.sorted { $0.count > $1.count }.first { slot in
         problem.contains(": \(slot):") || problem.contains("formulas.\(slot)")
      }
   }

   private func table(_ slots: [String]) -> Node
   {
      let (report, problem) = RulesetFormulas.report(project)
      let analysed = Dictionary(report.map { ($0.slot, $0) }) { first, _ in first }
      let wrong = RulesPanel.wrong_slot(problem, slots)

      let rows = slots.map { slot -> [DataTable.Cell] in
         let formula = RulesetFormulas.formula(project, slot)
         let range = formula.array("range")?.items ?? [0, 0]
         let found = analysed[slot].map { "[\($0.bounds.lo), \($0.bounds.hi)]" + ($0.clamp_active ? " clamps" : "") }
         let texts = [slot, formula.text("expr") ?? "", range.first?.words ?? "", range.last?.words ?? "",
                      slot == wrong ? RulesPanel.ERROR_TEXT : found ?? ""]

         return texts.map { text in
            var cell = DataTable.Cell(text, slot == wrong ? .error : .normal)
            cell.tip = slot == wrong ? problem : nil
            return cell
         }
      }

      let columns = [DataTable.Column("Formula", width: RulesPanel.NAME_WIDTH), DataTable.Column("Expression", .text),
                     DataTable.Column("Lowest", .text, width: RulesPanel.NUMBER_WIDTH),
                     DataTable.Column("Highest", .text, width: RulesPanel.NUMBER_WIDTH),
                     DataTable.Column("Analysed range", width: RulesPanel.ANALYSED_WIDTH)]
      let selected = picked.flatMap { slots.firstIndex(of: $0) }

      return Node(.table(DataTable(columns, rows, selected: selected,
                                   select: { [weak self] in self?.select(slots[$0]) },
                                   commit: { [weak self] in self?.set(slots[$0], column: $1, $2) })))
         .with(key: Key.FORMULAS)
   }

   private func editor(_ slot: String) -> Node
   {
      let names = ExpressionNames.of_formula(project, slot)
      let value = RulesetFormulas.formula(project, slot).text("expr") ?? ""
      return .row(.label(slot),
                  FormulaLook.node(fields, Key.EXPRESSION, value, names)
                  { [weak self] in
                     self?.set_expression(slot, $0) ?? false
                  })
   }

   private func trial(_ slots: [String], _ slot: String) -> Node
   {
      let inputs = RulesetFormulas.inputs(project, slot).map { input -> (name: String, range: ClosedRange<Int>) in
         let ends = input.range?.compactMap(\.integer) ?? []
         return (input.name, ends.count > 1 && ends[0] <= ends[1] ? ends[0]...ends[1] : RulesPanel.ANY_INPUT)
      }
      let made_for = "\(slot) \(inputs)"

      if values_for != made_for
      {
         values_for = made_for
         result = nil
         values = Dictionary(inputs.map {
            ($0.name, min(max($0.range.lowerBound, RulesPanel.FIRST_VALUE), $0.range.upperBound))
         }) { first, _ in first }
      }

      let boxes = inputs.map { name, range in
         Node.number(name, values[name] ?? range.lowerBound, range) { [weak self] in
            self?.values[name] = $0
            self?.refresh()
         }
      }
      let shown = result.flatMap { $0.revision == project.ruleset.revision ? $0.text : nil } ?? ""
      let choice = Node.choice(Key.FORMULA, slots, slot)
      { [weak self] in
         self?.tried = $0
         self?.refresh()
      }
      return .group("Try a formula", .column(
         .row([choice] + boxes),
         .row(.button("Evaluate") { [weak self] in self?.evaluate(slot) }, .label(shown).with(key: Key.RESULT))))
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func set(_ slot: String, column: Int, _ given: String)
   {
      let text = given.trimmed

      if column == Column.EXPRESSION
      {
         _ = set_expression(slot, text)
         return
      }

      guard let number = PythonNumber.parse(text) else
      {
         say("Ranges are whole numbers.")
         refresh()
         return
      }

      let (lowest, highest) = (column == Column.LOWEST ? number : nil, column == Column.HIGHEST ? number : nil)
      change_ruleset("Formula") { try RulesetFormulas.set(project, slot, lowest: lowest, highest: highest) }
   }

   private func set_expression(_ slot: String, _ text: String) -> Bool
   {
      return change_ruleset("Formula") { try RulesetFormulas.set(project, slot, expr: text) }
   }

   private func evaluate(_ slot: String)
   {
      fields.finish()
      let text: String

      do
      {
         text = "= \(try RulesetFormulas.value(project, slot, values))"
      }
      catch
      {
         text = words(for: error)
      }

      result = (project.ruleset.revision, text)
      refresh()
   }
}

extension BattlePanel
{
   /// Runs a change of the ruleset as one undo step; a refusal is told.
   @discardableResult
   func change_ruleset(_ label: String, _ work: () throws -> Void) -> Bool
   {
      return step(label) { try project.edit_ruleset(label, work) }
   }
}
