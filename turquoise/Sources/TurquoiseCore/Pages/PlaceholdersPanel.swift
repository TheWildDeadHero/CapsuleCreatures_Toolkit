import Foundation

/// The Placeholders tab of the Scripts page: the names and terms the game's texts may use.
final class PlaceholdersPanel: Panel
{
   enum Key
   {
      static let PLACEHOLDERS = "placeholder list"
      static let TERMS = "term list"
   }

   /// The columns that can be changed.
   private enum Column
   {
      static let NAME = 0
      static let KIND = 1
      static let VALUE = 2
      static let EXTRA = 3
      static let WORD = 1
      static let PLURAL = 2
   }

   private unowned let page: ScriptsPage
   private var picked: String?
   private var picked_term: String?

   init(_ page: ScriptsPage)
   {
      self.page = page
      super.init()
   }

   override func view() -> Node
   {
      guard let project = page.project, let surroundings = page.surroundings else
      {
         return .column()
      }

      let rows = project.placeholder_rows(surroundings)
      let terms = project.term_rows(surroundings.language)
      let problem = project.placeholder_problem(surroundings.page)

      return .column(
         .check("Field texts are markup ({name}, {prompt}, {@term})", project.has_markup) { [self] is_on in
            page.change("Markup") { project, _ in try project.set_markup(is_on) }
         },
         placeholder_table(rows).with(key: Key.PLACEHOLDERS, fills: true),
         .row(.button("Add...") { [self] in add() }.with(tip: "Declare a placeholder for a name"),
              .button("Remove") { [self] in with_picked("Remove " +
                                                        "placeholder") { try $0.remove_placeholder($2, $1.language) } }
                 .with(tip: "Remove the picked one; no text may use it", enabled: picked != nil),
              .button("Up") { [self] in with_picked("Move placeholder") { try $0.move_placeholder($2, by: -1) } }
                 .with(enabled: picked != nil),
              .button("Down") { [self] in with_picked("Move placeholder") { try $0.move_placeholder($2, by: 1) } }
                 .with(enabled: picked != nil)),
         .label("Terms: fixed words for {@concept} and for placeholders bound to them"),
         term_table(terms).with(key: Key.TERMS, fills: true),
         .row(.button("Add term...") { [self] in add_term() },
              .button("Remove term") { [self] in remove_term() }.with(tip: "Remove the picked term; nothing may use it",
                                                                      enabled: picked_term != nil)),
         .label(problem ?? "\(rows.count) placeholder(s), \(terms.count) term(s)", problem == nil ? .muted : .error))
   }

   // -- placeholders -------------------------------------------------------------------------------------------------

   private func placeholder_table(_ rows: [ScriptProject.PlaceholderRow]) -> Node
   {
      let kinds = ScriptPlaceholders.Kind.allCases.map(\.rawValue)
      let columns = [DataTable.Column("Placeholder", .text), DataTable.Column("Bound to", .choice(kinds)),
                     DataTable.Column("Value", .text), DataTable.Column("Form / slot", .text), DataTable.Column("Prints (cells)"),
                     DataTable.Column("Uses")]
      let cells = rows.map { row in
         [row.name, row.kind?.rawValue ?? "", PlaceholdersPanel.shown(row.value), PlaceholdersPanel.shown(row.extra),
          row.cells.map(String.init) ?? "", String(row.uses)].map { DataTable.Cell($0) }
      }

      return Node(.table(DataTable(columns, cells, selected: rows.firstIndex { $0.name == picked }, select: { [self] in
         picked = rows[$0].name
         refresh()
      }, commit: { [self] in commit(rows[$0], $1, $2) })))
   }

   private static func shown(_ value: Json) -> String { value.is_null ? "" : SequenceValue.shown(value) }

   private static func shown(_ extra: [(key: String, value: Json)]) -> String
   {
      return extra.map { "\($0.key) \(shown($0.value))" }.joined(separator: ", ")
   }

   /// What was typed as a value: a number where it is one.
   private static func value(_ text: some StringProtocol) -> Json
   {
      return Int(text).map(Json.int) ?? .string(String(text))
   }

   private func commit(_ row: ScriptProject.PlaceholderRow, _ column: Int, _ text: String)
   {
      if column == Column.NAME
      {
         if text != row.name, page.change("Rename placeholder", { try $0.rename_placeholder(row.name, to: text, $1) })
         {
            picked = text
         }

         return
      }

      // Another kind has other extra keys, so they go.
      guard let kind = column == Column.KIND ? ScriptPlaceholders.Kind(rawValue: text) : row.kind else
      {
         return
      }

      let typed = (column == Column.VALUE ? text : PlaceholdersPanel.shown(row.value)).trimmingCharacters(in: .whitespaces)
      let extra = column == Column.EXTRA ? PlaceholdersPanel.extra(text, kind) :
                  column == Column.KIND ? [] : row.extra.map { ($0.key, $0.value) }

      page.change("Placeholder") { project, surroundings in
         try project.bind_placeholder(row.name, kind, kind == .name ? PlaceholdersPanel.value(typed) : .string(typed),
                                      extra: extra, surroundings.page)
      }
   }

   /// The extra keys as typed: "slot 1", "form many", or only the value.
   private static func extra(_ text: String, _ kind: ScriptPlaceholders.Kind) -> [(String, Json)]
   {
      return text.split(separator: ",").compactMap { part in
         let words = part.split(separator: " ")

         guard let last = words.last else
         {
            return nil
         }

         return (words.count > 1 ? String(words[0]) : kind.extra_keys.first ?? "", value(last))
      }
   }

   private func with_picked(_ title: String, _ work: (ScriptProject, ScriptSurroundings, String) throws -> Void)
   {
      if let picked
      {
         page.change(title) { try work($0, $1, picked) }
      }
   }

   private func add()
   {
      if let name = host.ask_text("Add placeholder", "Name (lower case):", start: "")
      {
         page.change("Add placeholder") { try $0.add_placeholder(name, $1.page) }
      }
   }

   // -- terms --------------------------------------------------------------------------------------------------------

   private func term_table(_ rows: [ScriptProject.TermRow]) -> Node
   {
      let columns = [DataTable.Column("Concept"), DataTable.Column("Word", .text), DataTable.Column("Plural", .text),
                     DataTable.Column("Bound by"), DataTable.Column("Uses")]
      let cells = rows.map { row in
         [row.concept, row.word, row.plural, row.bindings.map { "{\($0)}" }.joined(separator: ", "),
          String(row.uses)].map { DataTable.Cell($0) }
      }

      return Node(.table(DataTable(columns, cells, selected: rows.firstIndex { $0.concept == picked_term }, select: { [self] in
         picked_term = rows[$0].concept
         refresh()
      }, commit: { [self] index, column, text in
         let row = rows[index]
         page.change("Term")
         {
            try $0.set_term(row.concept, word: column == Column.WORD ? text : row.word,
                            plural: (column == Column.PLURAL ? text : row.plural).trimmingCharacters(in: .whitespaces),
                            $1.page)
         }
      })))
   }

   private func add_term()
   {
      guard let concept = host.ask_text("Add term", "Concept (lower case):", start: ""),
            let word = host.ask_text("Add term", "Word for \(concept):", start: "") else
      {
         return
      }

      page.change("Term") { try $0.set_term(concept, word: word, plural: "", $1.page) }
   }

   private func remove_term()
   {
      if let picked_term
      {
         page.change("Remove term") { try $0.remove_term(picked_term, $1.language) }
      }
   }
}
