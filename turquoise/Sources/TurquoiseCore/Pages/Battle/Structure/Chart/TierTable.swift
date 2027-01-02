import Foundation

/// The table of the type chart's tiers.
final class TierTable
{
   private enum Column: String, TableColumn
   {
      case name = "Name", kind = "Kind", q8 = "Q8", factor = "Factor", exponent = "Exponent", message = "Message"
      case shade = "Shade", uses = "Cells", is_default = "Default"

      var title: String { rawValue }

      var input: DataTable.Input
      {
         switch self
         {
            case .name, .q8, .shade: return .text
            case .kind: return .choice(TypeChart.TIER_KINDS)
            case .message: return .choice([])
            default: return .fixed
         }
      }
   }

   private static let DEFAULT = "yes"

   private unowned let page: BattlePanel
   private unowned let rows: NamedRows

   init(_ page: BattlePanel, _ rows: NamedRows)
   {
      self.page = page
      self.rows = rows
   }

   private var project: BattleProject { page.project }

   func view(_ tiers: [ChartEdits.TierRow]) -> Node
   {
      let messages = [Node.NO_CHOICE] + ChartEdits.message_keys(project)
      let table = DataTable.keyed(tiers, { TierTable.cell($0, $1, messages) }, selected: rows.row,
                                  select: { [weak self] in self?.rows.pick(row: $0) },
                                  commit: { [weak self] in self?.enter($0, $1, $2.trimmed) })
      return Node(.table(table)).with(key: RowsPanel.Key.ROWS, fills: true)
   }

   private static func cell(_ row: ChartEdits.TierRow, _ column: Column, _ messages: [String]) -> DataTable.Cell
   {
      let is_scaling = row.kind == ChartEdits.SCALE

      switch column
      {
         case .name: return .init(row.name ?? "")
         case .kind: return .init(row.kind)
         case .q8: return .init(row.q8.is_null ? "" : row.q8.words, enabled: is_scaling)
         case .factor: return .init(row.factor.map { String(format: "x%g", $0) } ?? "")
         case .exponent: return .init(row.exponent.map(String.init) ?? "")
         case .message: return .init(row.message ?? Node.NO_CHOICE, enabled: !is_scaling, options: messages)
         case .uses: return .init("\(row.uses)")
         case .is_default: return .init(row.is_default ? DEFAULT : "")

         case .shade:
            return .init(row.shade ?? "", enabled: true, shade: TierShade.color(row),
                         tip: row.shade == nil ? "The default shade (type #rrggbb to choose one)" : nil)
      }
   }

   private func enter(_ row: ChartEdits.TierRow, _ column: Column, _ text: String)
   {
      guard let name = row.name else
      {
         return
      }

      switch column
      {
         case .name: rows.rename(name, to: text)
         case .kind: set(name, "decisive", text == ChartEdits.SCALE ? .null : .string(text))
         case .message: set(name, "message", text == Node.NO_CHOICE ? .null : .string(text))
         case .shade: set(name, "shade", text.isEmpty ? .null : .string(text))
         case .factor, .exponent, .uses, .is_default: break

         case .q8:
            guard let factor = Int(text) else
            {
               page.say("Q8 is a whole number (256 = x1).")
               page.refresh()
               return
            }

            set(name, "q8", .int(factor))
      }
   }

   private func set(_ name: String, _ key: String, _ value: Json)
   {
      page.change("Tier \(key)") { try ChartEdits.set_tier(project, name, key, value) }
   }
}
