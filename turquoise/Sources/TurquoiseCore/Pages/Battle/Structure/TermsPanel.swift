/// The game's words for the engine's concepts, such as what it calls a party.
final class TermsPanel: BattlePanel
{
   /// The words of the page's controls, and the key of the table.
   enum Label
   {
      static let PLURALS = "Plurals left out"
      static let RESET = "Reset to default"
      static let TERMS = "terms"
   }

   /// The columns of the table.
   enum Column: Int
   {
      case concept, one, many, source
   }

   private static let WORD_WIDTH = 160.0

   /// The picked rows.
   private var picked: Set<Int> = []

   override var id: String { "terms" }
   override var title: String { "Terms" }
   override var group: BattleGroup { .structure }

   private var concepts: [String] { BattleTerms.TERMS.keys }

   /// What the game itself says for a concept: null: nothing.
   private func given(_ concept: String) -> Json { project.section("terms")?[concept] ?? .null }

   private func has_own_plural(_ concept: String) -> Bool { given(concept).object?.has("many") == true }

   override func view() -> Node
   {
      let rules = BattleTerms.PLURAL_RULES
      let rule = BattleWords.plural_rule(project)

      return .column(
         .label("The game's words for what the engine calls party, trait, passive, ... Editor labels use them, and " +
                "battle texts write {@concept} or {@concept:many} for them. Greyed words are the engine's defaults; " +
                "a plural left out is derived by the plural rule.", .muted),
         .row([.choice(Label.PLURALS, rules, rule ?? rules[0])
         { [weak self] picked in
            let value = picked == rules[0] ? nil : picked

            if value != rule
            {
               self?.change("Plural rule") { try self.map { try BattleWords.set_plural_rule($0.project, value) } }
            }
         }]),
         table,
         .row([.button(Label.RESET) { [weak self] in self?.reset() }
                  .with(tip: "The selected concepts use the engine's words again", enabled: !picked.isEmpty)]),
         compile_line)
   }

   private var table: Node
   {
      let terms = BattleWords.terms(project)
      let concepts = concepts

      let rows = concepts.map { concept -> [DataTable.Cell] in
         let has_word = !given(concept).is_null
         let has_plural = has_own_plural(concept)
         let source = has_word ? "game word" + (has_plural ? "" : ", plural derived") : "engine default"
         return [DataTable.Cell(concept), DataTable.Cell(terms[concept]?.one ?? "", has_word ? .normal : .muted),
                 DataTable.Cell(terms[concept]?.many ?? "", has_plural ? .normal : .muted),
                 DataTable.Cell(source, .muted)]
      }
      let columns = [DataTable.Column("Concept", width: TermsPanel.WORD_WIDTH),
                     DataTable.Column("Word", .text, width: TermsPanel.WORD_WIDTH),
                     DataTable.Column("Plural", .text, width: TermsPanel.WORD_WIDTH), DataTable.Column("Source")]
      var table = DataTable(columns, rows, commit: { [weak self] row, column, text in
         Column(rawValue: column).map { self?.type(concepts[row], $0, text.trimmed, rows[row]) }
      })
      table.picked = picked
      table.pick = { [weak self] in
         self?.picked = $0
         self?.refresh()
      }
      return Node(.table(table)).with(key: Label.TERMS, fills: true)
   }

   private func type(_ concept: String, _ column: Column, _ text: String, _ cells: [DataTable.Cell])
   {
      let one = column == .one ? text : cells[Column.one.rawValue].text
      let many = column == .many ? text : cells[Column.many.rawValue].text

      guard !one.isEmpty else
      {
         say("A word can't be empty (\(Label.RESET) gives the engine's word back).")
         refresh()
         return
      }

      // A plural the engine derives anyway is not written, and a derived one follows the new word.
      let is_derived = column == .one && !has_own_plural(concept) || many == BattleWords.derived_plural(project, one)
      change("Word for \(concept)") { try BattleWords.set_term(project, concept, one, many: is_derived ? nil : many) }
   }

   private func reset()
   {
      let concepts = concepts
      let chosen = picked.sorted().filter(concepts.indices.contains).map { concepts[$0] }.filter { !given($0).is_null }

      if !chosen.isEmpty
      {
         change("Reset terms") { try chosen.forEach { try BattleWords.set_term(project, $0, nil) } }
      }
   }
}
