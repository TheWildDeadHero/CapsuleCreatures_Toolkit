/// A page of the Structure group: notes on what it edits above its controls, and the compiler's answer below them.
class StructurePanel: BattlePanel
{
   override var group: BattleGroup { .structure }

   /// What the page says above its controls.
   var note: String { "" }

   /// The page's controls.
   func content() -> [Node] { [] }

   override func view() -> Node { .column([.label(note, .muted)] + content() + [compile_line]) }

   // -- the platforms ------------------------------------------------------------------------------------------------

   /// The platforms the game builds for. When they can't be read it is the engine's usual one.
   var build_targets: [String] { (try? project.targets()) ?? StatEdits.chosen(nil) }

   /// Why the platforms can't be read, or nil.
   var targets_problem: String?
   {
      do
      {
         _ = try project.targets()
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// A line with how much of the engine's room is used.
   static func budget_line(_ text: String, is_over: Bool) -> Node { .label(text, is_over ? .error : .normal) }

   /// The same for a count that may fail to be read; then the line says why.
   static func budget_line(_ count: () throws -> (text: String, is_over: Bool)) -> Node
   {
      do
      {
         let (text, is_over) = try count()
         return budget_line(text, is_over: is_over)
      }
      catch
      {
         return budget_line(words(for: error), is_over: true)
      }
   }
}

/// A page with one list of named entries in a table.
class RowsPanel: StructurePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let ROWS = "rows"
   }

   private(set) lazy var rows = make_rows()

   /// The page's list.
   func make_rows() -> NamedRows { fatalError("a page with rows makes its list") }

   override func pick(_ entry: String) -> Bool { rows.pick(entry) }

   /// The table of the list: a row per entry, in the list's order.
   func table<Row, Column: TableColumn>(_ shown: [Row], _ cell: (Row, Column) -> DataTable.Cell,
                                        commit: @escaping (Row, Column, String) -> Void,
                                        _ finish: (inout DataTable) -> Void = { _ in }) -> Node
   {
      var table = DataTable.keyed(shown, cell, selected: rows.row, select: { [weak self] in
         self?.rows.pick(row: $0)
      }, commit: commit)
      finish(&table)
      return Node(.table(table)).with(key: Key.ROWS, fills: true)
   }
}
