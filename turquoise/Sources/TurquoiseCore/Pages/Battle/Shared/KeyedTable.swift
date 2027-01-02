/// A column of a page's table, known by name instead of by number.
protocol TableColumn: CaseIterable, Equatable
{
   var title: String { get }
   var input: DataTable.Input { get }

   /// Its width in points, or nil for a share of the rest.
   var width: Double? { get }
}

extension TableColumn
{
   var input: DataTable.Input { .fixed }
   var width: Double? { nil }
}

extension DataTable
{
   /// A table of a page's rows.
   /// - Parameters:
   ///   - cell: what a row shows in a column.
   ///   - commit: takes what is entered in a cell. It is called for cells that can be changed and only when the text
   ///     is another one.
   static func keyed<Row, Column: TableColumn>(
      _ rows: [Row], _ cell: (Row, Column) -> Cell, selected: Int? = nil,
      select: @escaping (Int) -> Void = { _ in },
      commit: @escaping (Row, Column, String) -> Void = { _, _, _ in }) -> DataTable
   {
      let columns = Array(Column.allCases)
      let cells = rows.map { row in columns.map { cell(row, $0) } }

      return DataTable(columns.map { DataTable.Column($0.title, $0.input, width: $0.width) }, cells,
                       selected: selected, select: select, commit: { row, column, text in
         guard rows.indices.contains(row), columns.indices.contains(column), cells[row][column].is_enabled,
               cells[row][column].text != text else
         {
            return
         }

         commit(rows[row], columns[column], text)
      })
   }
}
