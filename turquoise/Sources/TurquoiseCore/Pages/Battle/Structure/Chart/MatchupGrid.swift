/// The grid of matchups: a row per attacking type, a column per defending one. A click gives a cell the picked tier, a
/// right click the next one.
final class MatchupGrid
{
   /// The keys of the grid's controls.
   enum Key
   {
      static let GRID = "matchups"
      static let BRUSH = "brush"
   }

   /// How much of a tier's name a cell shows, and how much of a type's name a column's head.
   private static let CELL_LETTERS = 4
   private static let HEAD_LETTERS = 5

   private static let CELL_WIDTH = 52.0
   private static let NAME_WIDTH = 110.0

   private unowned let page: BattlePanel

   /// The tier a click gives.
   private var brush: String?

   init(_ page: BattlePanel) { self.page = page }

   private var project: BattleProject { page.project }

   func view(_ tiers: [ChartEdits.TierRow]) -> Node
   {
      let names = tiers.compactMap(\.name)
      brush = BattlePanel.kept(brush, in: names)

      return .column(
         .row(.choice("Matchups (rows attack, columns defend). A click sets the tier", names, brush) { [weak self] in
                 self?.brush = $0
                 self?.page.refresh()
              }.with(key: Key.BRUSH),
              .label("A right click steps to the next tier.")),
         Node(.table(table(tiers))).with(key: Key.GRID, fills: true))
   }

   private func table(_ tiers: [ChartEdits.TierRow]) -> DataTable
   {
      let types = ChartEdits.type_names(project)
      let default_tier = ChartEdits.default_tier(project)
      let heads = types.map { DataTable.Column(String($0.prefix(MatchupGrid.HEAD_LETTERS)),
                                               width: MatchupGrid.CELL_WIDTH) }

      let rows = zip(types, ChartEdits.grid(project)).map { attacker, line in
         [DataTable.Cell(attacker)] + zip(types, line).map { defender, value in
            let name = value.words
            let tier = tiers.first { $0.name == value.text }
            let unknown = tier == nil ? " (no such tier)" : ""
            let text = value.text != nil && value.text == default_tier ? "" : name.prefix(MatchupGrid.CELL_LETTERS)
            return DataTable.Cell(String(text), enabled: true, shade: TierShade.color(tier),
                                  tip: "\(attacker) attacking \(defender): \(name)\(unknown)")
         }
      }

      var table = DataTable([DataTable.Column("", width: MatchupGrid.NAME_WIDTH)] + heads, rows, selected: nil,
                            select: { _ in })
      table.click = { [weak self] in self?.click($0, $1 - 1, $2) }
      return table
   }

   /// The column counts the defending types, without the attackers' names.
   private func click(_ row: Int, _ column: Int, _ button: PixelPicture.MouseButton)
   {
      let types = ChartEdits.type_names(project)

      guard types.indices.contains(row), types.indices.contains(column) else
      {
         return
      }

      let (attacker, defender) = (types[row], types[column])
      let next = button == .left ? brush : try? ChartEdits.step_tier(project, attacker, defender, by: 1)

      guard let next, ChartEdits.matchup(project, attacker, defender).text != next else
      {
         return
      }

      page.change("Type chart") { try ChartEdits.set_matchup(project, attacker, defender, .string(next)) }
   }
}
