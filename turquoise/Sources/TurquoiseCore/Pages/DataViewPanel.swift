/// Shows a JSON file the Studio has no page for. Nothing in it can be changed.
final class DataViewPanel: Panel
{
   static let ENTRIES = "data entries"
   private static let NAME_WIDTH = 320.0

   private let file: DataView

   /// The entries gone into, the file first.
   private var way: [DataView.Entry]
   private let close: () -> Void

   /// - Parameter close: called when the user is done with it.
   init(_ file: DataView, close: @escaping () -> Void)
   {
      self.file = file
      self.close = close
      way = [file.top]
      super.init()
   }

   private var shown: [DataView.Entry] { way.last?.entries ?? [] }

   private func enter(_ row: Int)
   {
      if shown.indices.contains(row), shown[row].is_container
      {
         way.append(shown[row])
         refresh()
      }
   }

   private func leave()
   {
      way.removeLast()
      refresh()
   }

   override func view() -> Node
   {
      let table = DataTable([DataTable.Column("Key", width: DataViewPanel.NAME_WIDTH), DataTable.Column("Value")],
                            shown.map { [DataTable.Cell($0.name), DataTable.Cell($0.summary)] },
                            activate: { [weak self] in self?.enter($0) })

      return .column(
         .label(file.banner),
         .row(.button("Up") { [weak self] in self?.leave() }.with(enabled: way.count > 1),
              .label(way.map(\.name).joined(separator: " › "), .muted).with(fills: true),
              .button("Close") { [weak self] in self?.close() }),
         Node(.table(table)).with(key: DataViewPanel.ENTRIES, fills: true),
         .label("Double-click an entry to see what is in it.", .muted)).with(fills: true)
   }
}
