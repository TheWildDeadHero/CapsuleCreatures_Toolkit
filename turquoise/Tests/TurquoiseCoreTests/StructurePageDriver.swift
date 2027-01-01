import XCTest
@testable import TurquoiseCore

/// Uses a page of the Battle page's Structure group as a user does, on a small battle of its own.
final class StructurePageDriver<Page: BattlePanel>
{
   let battle: TestBattle
   let page: Page
   let host = SilentHost()

   /// What the page said in the status line, oldest first.
   private(set) var said: [String] = []

   init(_ prepare: (BattleProject) throws -> Void = { _ in }) throws
   {
      battle = try TestBattle()
      page = Page(battle.project)
      page.host = host
      page.on_status = { [weak self] in self?.said.append($0) }
      try battle.project.edit("Prepare") { try prepare(battle.project) }
   }

   var project: BattleProject { battle.project }
   var structure: JsonObject { project.structure.data }
   var view: Node { page.view() }

   /// The texts of the page's labels.
   var labels: [String]
   {
      return view.all.compactMap { if case .label(let text, _) = $0.kind { return text } else { return nil } }
   }

   func shows(_ part: String) -> Bool { labels.contains { $0.contains(part) } }

   /// Whether a button, a field or a table can be used.
   func is_enabled(_ name: String) -> Bool
   {
      return view.all.first { ($0.key == name || $0.label == name) && $0.label != nil }?.is_enabled == true
   }

   // -- tables -------------------------------------------------------------------------------------------------------

   private func place(_ row: String, _ column: String, _ table: DataTable) throws -> (row: Int, column: Int)
   {
      guard let found = table.rows.firstIndex(where: { $0.contains { $0.text == row } }),
            let column = table.columns.firstIndex(where: { $0.title == column }) else
      {
         throw DocumentError("no cell \(row), \(column) in \(table.rows.map { $0.map(\.text) })")
      }

      return (found, column)
   }

   /// A cell by a text of its row and its column's title.
   func cell(_ row: String, _ column: String, in key: String = RowsPanel.Key.ROWS) throws -> DataTable.Cell
   {
      let table = try view.table(key)
      let place = try place(row, column, table)
      return table.rows[place.row][place.column]
   }

   /// Enters a text in a cell. Throws when the user could not: the cell is fixed or has no such choice.
   func enter(_ row: String, _ column: String, _ text: String, in key: String = RowsPanel.Key.ROWS) throws
   {
      let table = try view.table(key)
      let place = try place(row, column, table)
      let cell = table.rows[place.row][place.column]

      guard cell.is_enabled else
      {
         throw DocumentError("\(row), \(column) is disabled")
      }

      switch cell.input ?? table.columns[place.column].input
      {
         case .fixed:
            throw DocumentError("\(column) is fixed")

         case .choice(let names) where !names.contains(text):
            throw DocumentError("\(column) has no \(text): \(names)")

         default:
            table.commit(place.row, place.column, text)
      }
   }

   func select(_ row: String, in key: String = RowsPanel.Key.ROWS) throws
   {
      let table = try view.table(key)
      table.select(try place(row, table.columns[0].title, table).row)
   }

   /// The texts of a column.
   func column(_ title: String, in key: String = RowsPanel.Key.ROWS) throws -> [String]
   {
      let table = try view.table(key)
      let index = table.columns.firstIndex { $0.title == title }
      return index.map { index in table.rows.map { $0[index].text } } ?? []
   }

   // -- undo steps ---------------------------------------------------------------------------------------------------

   /// Checks that an action is one undo step with a label, and that undoing and redoing it works.
   func expect(_ label: String, file: StaticString = #filePath, line: UInt = #line, _ act: () throws -> Void) rethrows
   {
      let told = host.asked.count
      let before = state
      try act()
      let document = page.document
      XCTAssertEqual(document.undo_label, label, "told: \(host.asked.dropFirst(told))", file: file, line: line)
      let after = state
      XCTAssertTrue(before != after, "\(label) changed nothing", file: file, line: line)

      document.undo()
      XCTAssertTrue(state == before, "\(label) is not taken back by one undo", file: file, line: line)
      document.redo()
      XCTAssertTrue(state == after, "\(label) is not done again by redo", file: file, line: line)
   }

   /// Checks that an action is refused or changes nothing.
   func expect_nothing(file: StaticString = #filePath, line: UInt = #line, _ act: () throws -> Void) rethrows
   {
      let before = state
      try act()
      XCTAssertTrue(state == before, "changed: \(page.document.undo_label ?? "")", file: file, line: line)
   }

   private var state: [String] { project.edited_documents.map { JsonText.format_flat(.object($0.data)) } }
}
