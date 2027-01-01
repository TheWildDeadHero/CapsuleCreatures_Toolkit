/// What becomes of a record that is typed in when this game gets it from another game, or from itself.
final class TransferPreviewBox
{
   /// The keys of its controls.
   enum Key
   {
      static let RESULTS = "transfer_results"
   }

   private unowned let page: BattlePanel
   private let inputs: RecordInputs

   /// The sending game's battle manifest; empty for this battle data.
   private var sender = ""

   private var rows: [[String]] = []
   private var message: Node?

   init(_ page: BattlePanel)
   {
      self.page = page
      inputs = RecordInputs(page)
   }

   func view() -> Node
   {
      let titles = ["Role", "Value", "From"]
      let table = DataTable(titles.map { .init($0) }, rows.map { $0.map { DataTable.Cell($0) } })

      let source = Node.row(
         .text("Sent by", sender, placeholder: "this battle data (its own record, canonical form)") { [weak self] in
            self?.sender = $0
            self?.page.refresh()
         }.with(fills: true),
         .button("Browse…") { [weak self] in self?.browse() }.with(tip: "Another game's battle.json"))

      let run = Node.button("Import") { [weak self] in self?.run() }
         .with(tip: "Export the record from the sender, import it here")

      return .split(is_horizontal: true,
                    .column([source] + inputs.view() + [run]).with(width: DerivedPreviewBox.INPUT_WIDTH),
                    .column(Node(.table(table)).with(key: Key.RESULTS, fills: true), message).with(fills: true))
   }

   private func browse()
   {
      let folder = sender.isEmpty ? nil : Files.folder(of: sender)

      if let path = page.host.open_file(FileQuestion("Sending battle data", ["json"], folder: folder))
      {
         sender = path
         page.refresh()
      }
   }

   private func run()
   {
      do
      {
         let path = sender.trimmed
         let result = try TransferPreview(page.project, inputs.species, inputs.values(),
                                          from: path.isEmpty ? nil : path)

         rows = result.record.entries.map { role, value in
            let source = result.rederived.contains(role) ? "re-derived"
                         : result.received.contains(role) ? "the record" : "receiver default"
            return [role, RecordPreview.text(of: value), source]
         }
         message = .label("\(result.bytes) transfer bytes; flags: \(BattleEditing.listed(result.flags)); re-derived: " +
                          BattleEditing.listed(result.rederived))
      }
      catch
      {
         (rows, message) = ([], .label(words(for: error), .error))
      }

      page.refresh()
   }
}
