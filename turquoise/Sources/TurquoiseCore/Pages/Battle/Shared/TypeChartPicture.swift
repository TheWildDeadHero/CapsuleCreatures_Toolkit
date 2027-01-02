/// The type chart as a picture: a row per attacking type, a column per defending one, and the tier of each pair in the
/// tier's color. The default tier's cells stay blank.
struct TypeChartPicture
{
   /// Points per pixel.
   static let ZOOM = 2

   private static let LEAST_WIDTH = 30
   private static let CELL_HEIGHT = 14
   private static let MARGIN = 3

   private static let BACKGROUND = DrawColor(0xFF, 0xFF, 0xFF)
   private static let LINE = DrawColor(0xD0, 0xD0, 0xD0)
   private static let TEXT = DrawColor(0x20, 0x20, 0x20)

   // The colors of tiers without a shade of their own. Those of factors go by how often they double or halve.
   private static let ZERO_SHADE = "#c0c0c0"
   private static let KO_SHADE = "#f0a0f0"
   private static let ABOVE_SHADES = ["#bfe8bf", "#8fd88f", "#60c060"]
   private static let BELOW_SHADES = ["#f0d0c0", "#e8b0a0", "#d89080"]

   let types: [String]

   /// The tier of each pair, by attacker and defender.
   let grid: [[Json]]
   let image: PixelImage

   /// Where each type's column starts, and where the last one ends.
   private let starts: [Int]

   init(_ project: BattleProject)
   {
      types = ChartEdits.type_names(project)
      grid = ChartEdits.grid(project)

      let longest = types.map(PixelDrawing.width).max() ?? 0
      let left = longest + TypeChartPicture.MARGIN + TypeChartPicture.MARGIN
      starts = TypeChartPicture.columns(types, grid, left, default_tier: ChartEdits.default_tier(project))
      image = TypeChartPicture.draw(types, grid, starts, project)
   }

   /// Where the columns start when each is as wide as its type's name and its tiers.
   private static func columns(_ types: [String], _ grid: [[Json]], _ left: Int, default_tier: String?) -> [Int]
   {
      return types.enumerated().reduce(into: [left]) { starts, type in
         let tiers = grid.compactMap { $0.indices.contains(type.offset) ? $0[type.offset] : nil }
         let texts = [type.element] + tiers.map { text(of: $0, default_tier: default_tier) }
         let widest = texts.map(PixelDrawing.width).max() ?? 0
         starts.append((starts.last ?? left) + max(widest + MARGIN + MARGIN, LEAST_WIDTH))
      }
   }

   /// The color of a tier's cells: its own, else one from its kind and factor; nil for x1 and for no tier.
   static func shade(of row: ChartEdits.TierRow?) -> String?
   {
      guard let row, row.shade == nil else
      {
         return row?.shade
      }

      if row.kind != ChartEdits.SCALE
      {
         return row.kind == "zero" ? ZERO_SHADE : KO_SHADE
      }

      guard let factor = row.factor, factor != 1 else
      {
         return nil
      }

      let steps = max(1, row.exponent.map(abs) ?? 1)
      let shades = factor > 1 ? ABOVE_SHADES : BELOW_SHADES
      return shades[min(steps, shades.count) - 1]
   }

   /// A cell's text: its tier, or nothing for the default.
   static func text(of tier: Json, default_tier: String?) -> String
   {
      return tier == .optional(default_tier) ? "" : tier.words
   }

   private static func draw(_ types: [String], _ grid: [[Json]], _ starts: [Int],
                            _ project: BattleProject) -> PixelImage
   {
      let (width, height) = ((starts.last ?? 0) + 1, (types.count + 1) * CELL_HEIGHT + 1)
      var drawing = PixelDrawing(w: width, h: height, BACKGROUND)
      let default_tier = ChartEdits.default_tier(project)
      let tiers = Dictionary(ChartEdits.tier_rows(project).map { ($0.name ?? "", $0) }) { first, _ in first }

      for (index, name) in types.enumerated()
      {
         drawing.write(starts[index] + MARGIN, MARGIN, name, TEXT)
         drawing.write(MARGIN, (index + 1) * CELL_HEIGHT + MARGIN, name, TEXT)
      }

      for (row, tiers_of_row) in grid.enumerated()
      {
         for (column, tier) in tiers_of_row.enumerated() where column + 1 < starts.count
         {
            let width = starts[column + 1] - starts[column]
            let area = CellArea(starts[column], (row + 1) * CELL_HEIGHT, width + 1, CELL_HEIGHT + 1)

            if let shade = shade(of: tiers[tier.words]), let color = Color8(manifest: .string(shade))
            {
               drawing.fill(area, DrawColor(color.r, color.g, color.b))
            }

            drawing.frame(area, LINE)
            drawing.write(area.x + MARGIN, area.y + MARGIN, text(of: tier, default_tier: default_tier), TEXT)
         }
      }

      return drawing.image
   }

   /// The pair at a place of the picture, or nil outside of the cells.
   func pair(x: Int, y: Int) -> (attacker: String, defender: String)?
   {
      let row = y / TypeChartPicture.CELL_HEIGHT - 1

      guard let column = starts.lastIndex(where: { $0 <= x }), types.indices.contains(column),
            types.indices.contains(row) else
      {
         return nil
      }

      return (types[row], types[column])
   }

   /// The middle of a pair's cell.
   func place(attacker: Int, defender: Int) -> (x: Int, y: Int)
   {
      let half = 2
      return ((starts[defender] + starts[defender + 1]) / half,
              (attacker + 1) * TypeChartPicture.CELL_HEIGHT + TypeChartPicture.CELL_HEIGHT / half)
   }
}
