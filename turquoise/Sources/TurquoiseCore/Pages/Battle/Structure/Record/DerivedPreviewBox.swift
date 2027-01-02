/// The derived roles of a record that is typed in, as the engine reads and writes them.
final class DerivedPreviewBox
{
   /// The keys of its controls.
   enum Key
   {
      static let RESULTS = "derived_results"
   }

   static let INPUT_WIDTH = 320.0

   private static let EXPLANATION = "record_value(): what the engine reads (unstored and not-held roles are computed " +
                                    "on read); rederive(): what it writes into a stored derived role."

   private unowned let page: BattlePanel
   private let inputs: RecordInputs

   /// Whether it ran: the results then follow every change.
   private var has_run = false

   init(_ page: BattlePanel)
   {
      self.page = page
      inputs = RecordInputs(page)
   }

   private func results() -> (rows: [[DataTable.Cell]], message: Node?)
   {
      guard has_run else
      {
         return ([], nil)
      }

      do
      {
         let rows = try RecordPreview.derived_rows(page.project, inputs.species, inputs.values()).map { row in
            ["\(row.index)", row.role, row.state, RecordPreview.text(of: row.value),
             RecordPreview.text(of: row.rederived)].map { DataTable.Cell($0) }
         }
         return (rows, .label(DerivedPreviewBox.EXPLANATION, .muted))
      }
      catch
      {
         return ([], .label(words(for: error), .error))
      }
   }

   func view() -> Node
   {
      let (rows, message) = results()
      let titles = ["#", "Role", "Read as", "record_value()", "rederive() writes"]
      let table = Node(.table(DataTable(titles.map { .init($0) }, rows))).with(key: Key.RESULTS, fills: true)
      let run = Node.button("Run") { [weak self] in
         self?.has_run = true
         self?.page.refresh()
      }.with(tip: "Every derived role of this record, as the engine reads it")

      return .split(is_horizontal: true, .column(inputs.view() + [run]).with(width: DerivedPreviewBox.INPUT_WIDTH),
                    .column(table, message).with(fills: true))
   }
}
