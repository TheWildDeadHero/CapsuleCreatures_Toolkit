/// One list of the Flags & Tags page: the names in the order of their bits, with their uses.
final class NameBox
{
   private enum Column: String, TableColumn
   {
      case bit = "#", name = "Name", uses = "Uses"

      var title: String { rawValue }
      var input: DataTable.Input { self == .name ? .text : .fixed }
   }

   private static let UNKNOWN_COUNT = "?"

   private unowned let page: BattlePanel
   private let list: FlagEdits.List

   let rows: NamedRows

   init(_ page: BattlePanel, _ list: FlagEdits.List)
   {
      self.page = page
      self.list = list
      let project = page.project

      rows = NamedRows(page, word: list.singular, names: { FlagEdits.names(project, list) }, .init(
         remove: { try FlagEdits.remove(project, list, $0) },
         rename: { _ = try FlagEdits.rename(project, list, $0, to: $1) },
         move: { try FlagEdits.move(project, list, $0, by: $1) }))
   }

   func view() -> Node
   {
      let names = rows.names()

      // The counts are unknown while a source file can't be read.
      let counts = try? FlagEdits.use_counts(page.project, list)
      let table = DataTable.keyed(Array(names.enumerated()), { (row, column: Column) in
         switch column
         {
            case .bit: return .init("\(row.offset)")
            case .name: return .init(row.element)
            case .uses: return .init(counts?[row.element].map(String.init) ?? NameBox.UNKNOWN_COUNT)
         }
      }, selected: rows.row, select: { [weak self] in self?.rows.pick(row: $0) },
         commit: { [weak self] in self?.rows.rename($0.element, to: $2) })

      return .column(
         StructurePanel.budget_line("\(names.count)/\(list.most) \(list.key)", is_over: names.count > list.most),
         Node(.table(table)).with(key: list.key, fills: true),
         rows.buttons(.init(add: "Add a \(list.singular) after the selected one",
                            remove: "Remove the selected \(list.singular) (nothing may use it)",
                            rename: "Rename it; every use follows", up: "Lower bit", down: "Higher bit"),
                      add: { [weak self] in self?.add() }),
         .label(used_by)).with(fills: true)
   }

   /// What uses the picked name.
   private var used_by: String
   {
      guard let name = rows.picked else
      {
         return ""
      }

      do
      {
         let users = try FlagEdits.uses(page.project, list, name)
         return "\(name) is used by: \(BattleEditing.listed(users, none: "nothing"))"
      }
      catch
      {
         return "Uses unknown while a source does not parse (\(words(for: error)))"
      }
   }

   private func add()
   {
      rows.ask_to_add("Name (a lower-case identifier):") { _ = try FlagEdits.add(page.project, list, $0, at: $1) }
   }
}
