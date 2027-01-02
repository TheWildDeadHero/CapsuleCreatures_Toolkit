// The tables of a method: which group two inputs give.
extension CombinationPanel
{
   /// The words of the tables' controls, and the key of the grid.
   enum TableLabel
   {
      static let TABLE = "Table"
      static let KEY = "Keyed by"
      static let SYMMETRIC = "Symmetric"
      static let ADD = "Add table…"
      static let REMOVE = "Remove table"
      static let CELLS = "cells"
   }

   private static let CELL_WIDTH = 80.0

   func tables(_ name: String, _ method: JsonObject) throws -> Node
   {
      let tables = CombineTableEdits.tables(of: method)
      table_name = BattlePanel.kept(table_name, in: tables.map(\.name))
      let shown = tables.first { $0.name == table_name }?.table
      let fields = SpeciesFieldEdits.fields(project).filter { !$0.values.isEmpty }.map(\.name)

      return .column(
         .row(.choice(TableLabel.TABLE, tables.map(\.name), table_name)
              { [weak self] in
                 self?.table_name = $0
                 self?.refresh()
              }.with(enabled: shown != nil),
              .choice(TableLabel.KEY, [CombineTableEdits.TYPE_KEY] + fields, shown?.text("key"))
              { [weak self] key in
                 self?.set_table { try CombineTableEdits.set_key($0, $1, $2, key) }
              }.with(enabled: shown != nil),
              .check(TableLabel.SYMMETRIC, shown.map { $0["symmetric"].flag ?? true } ?? false)
              { [weak self] is_on in
                 self?.set_table { try CombineTableEdits.set_symmetric($0, $1, $2, is_on) }
              }.with(enabled: shown != nil),
              .button(TableLabel.ADD) { [weak self] in self?.add_table() }.with(tip: "A table keyed by the first type"),
              .button(TableLabel.REMOVE) { [weak self] in self?.remove_table() }
                 .with(tip: "Remove it (refused while a rule names it)", enabled: shown != nil)),
         try shown.map { try grid(name, $0) })
   }

   private func set_table(_ label: String = "Combination table", _ work: (BattleProject, String, String) throws -> Void)
   {
      if let table_name
      {
         edit(label) { try work($0, $1, table_name) }
      }
   }

   private func add_table()
   {
      if let name = ask("Add table", "Name (lower case):")
      {
         edit("Add combination table")
         {
            try CombineTableEdits.add($0, $1, name, key: CombineTableEdits.TYPE_KEY)
            table_name = name
         }
      }
   }

   private func remove_table()
   {
      set_table("Remove combination table") { try CombineTableEdits.remove($0, $1, $2) }
   }

   /// The groups: the first input's value down, the second's across.
   private func grid(_ name: String, _ table: JsonObject) throws -> Node
   {
      let values = CombineTableEdits.key_values(project, table["key"].words)
      let is_symmetric = table["symmetric"].flag ?? true
      let cells = try CombineTableEdits.cells(project, name, table_name ?? "")
      let pairs = cells.map { ([$0.a.words, $0.b.words], $0.group.words) }
      let groups = Dictionary(pairs, uniquingKeysWith: { $1 })

      let rows = values.map { a in
         [DataTable.Cell(a, .heading, input: .fixed)] + values.map { b in
            DataTable.Cell(groups[[a, b]] ?? (is_symmetric ? groups[[b, a]] : nil) ?? "")
         }
      }
      let columns = [DataTable.Column("", width: CombinationPanel.CELL_WIDTH)] +
                    values.map { DataTable.Column($0, .text, width: CombinationPanel.CELL_WIDTH) }
      let table = DataTable(columns, rows, commit: { [weak self] row, column, text in
         let group: Json? = text.is_blank ? nil : .string(text.trimmed)
         self?.set_table("Combination cell")
         {
            try CombineTableEdits.set_cell($0, $1, $2, .string(values[row]), .string(values[column - 1]), group)
         }
      })
      return Node(.table(table)).with(key: TableLabel.CELLS, fills: true, height: CombinationPanel.GRID_HEIGHT)
   }
}
