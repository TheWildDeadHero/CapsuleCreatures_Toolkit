/// What a stat gets when a creature comes from a game that doesn't have it: a row per stat, a column per role with a
/// value for each stat, and one for all of them.
final class TransferDefaultsTable
{
   /// The keys of its controls.
   enum Key
   {
      static let TABLE = "transfer_defaults_table"
   }

   private static let ALL = "All"

   /// The columns before those of the roles: the stat and all roles.
   private static let FIXED_COLUMNS = 2

   private unowned let page: BattlePanel

   init(_ page: BattlePanel) { self.page = page }

   func view() -> Node
   {
      let roles = RecordEdits.per_stat_roles(page.project)
      let shown = RecordEdits.transfer_defaults(page.project)

      let cells = shown.map { row -> [DataTable.Cell] in
         let values = row.values.values.map(\.words)
         let all = row.given && row.uniform ? values.first ?? "" : ""
         let style: TextStyle = row.given ? .normal : .muted
         return [DataTable.Cell(row.stat ?? "")] + ([all] + values).map { DataTable.Cell($0, style) }
      }
      let columns = [DataTable.Column("Stat")] + ([TransferDefaultsTable.ALL] + roles).map { .init($0, .text) }

      let table = DataTable(columns, cells, commit: { [weak self] row, column, text in
         let role = column < TransferDefaultsTable.FIXED_COLUMNS ? nil
                                                                 : roles[column - TransferDefaultsTable.FIXED_COLUMNS]
         shown[row].stat.map { self?.enter($0, role, text.trimmed) }
      })

      return .column(.label("A stat the sending game lacks gets these values. Grey: the engine's 0. Type a value; " +
                            "empty a cell to drop it.", .muted),
                     Node(.table(table)).with(key: Key.TABLE, fills: true))
   }

   private func enter(_ stat: String, _ role: String?, _ text: String)
   {
      guard text.allSatisfy({ $0.isASCII && $0.isNumber }) else
      {
         page.say("Transfer defaults are whole numbers.")
         page.refresh()
         return
      }

      page.change("Transfer default")
      {
         try RecordEdits.set_transfer_default(page.project, stat, Int(text), role: role)
      }
   }
}
