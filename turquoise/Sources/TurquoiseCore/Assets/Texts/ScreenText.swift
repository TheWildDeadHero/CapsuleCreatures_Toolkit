/// Draws texts as the engine prints them on a text layer: one glyph per cell of 8 by 8 pixels.
struct ScreenText
{
   /// How a line lies on its anchor column.
   enum Alignment
   {
      case left, center, right
   }

   /// The screen, in pixels.
   static let WIDTH = 240
   static let HEIGHT = 160

   /// Columns of a layer; fewer are on the screen.
   private static let LAYER_COLUMNS = 32

   /// The letters' color in each style.
   private static let INKS = [Color5(31, 31, 31), Color5(31, 28, 8), Color5(12, 28, 31), Color5(31, 16, 24)]
   private static let SHADOW = Color5(2, 3, 8)
   private static let BOX_FILL = Color5(3, 5, 12)
   private static let BOX_FRAME = Color5(26, 28, 31)

   /// Where a page of credits has its heading and its names, and the column in their middle.
   private static let HEADING_ROW = 14
   private static let NAMES_ROW = 16
   private static let CREDITS_COLUMN = 15
   private static let HEADING_STYLE = 1

   /// The text box of a cutscene, in cells, and the column its text starts in.
   private static let BOX = CellArea(0, 14, 30, 6)
   private static let BOX_TEXT_COLUMN = 2

   /// Shown for a character the page lacks.
   private static let STAND_IN = "?"

   private(set) var image = PixelImage(w: WIDTH, h: HEIGHT, fill: Color5.BLACK.expanded)
   private let page: CodePage
   private let font: ScreenFont

   init(_ page: CodePage, _ font: ScreenFont)
   {
      self.page = page
      self.font = font
   }

   /// The codes a line prints, one per cell; nil: an empty cell.
   private func codes(_ line: String) -> [Int?]
   {
      let stand_in = page.codes(of: ScreenText.STAND_IN)?.first
      return page.pieces(of: line).flatMap { $0.codes?.map { $0 } ?? [stand_in] }
   }

   /// Prints a text from an anchor column and a row.
   mutating func print(_ text: String, _ column: Int, _ row: Int, _ alignment: Alignment = .left, style: Int = 0,
                       is_opaque: Bool = false, end: Int = LAYER_COLUMNS)
   {
      for (index, line) in text.components(separatedBy: "\n").enumerated()
      {
         let codes = codes(line)
         let shift = alignment == .left ? 0 : alignment == .center ? codes.count / 2 : codes.count - 1
         let start = max(0, column - shift)

         for (at, code) in codes.enumerated() where start + at < end
         {
            if let cell = code.flatMap({ font.cells[$0] })
            {
               draw(cell, start + at, row + index, ScreenText.INKS[style], is_opaque)
            }
         }
      }
   }

   private mutating func draw(_ cell: [UInt8], _ column: Int, _ row: Int, _ ink: Color5, _ is_opaque: Bool)
   {
      let size = ScreenFont.CELL

      for (place, value) in cell.enumerated() where value != ScreenFont.EMPTY || is_opaque
      {
         let color = value == ScreenFont.INK ? ink : value == ScreenFont.SHADOW
            ? ScreenText.SHADOW : ScreenText.BOX_FILL
         image.put(column * size + place % size, row * size + place / size, color.expanded)
      }
   }

   /// Draws an empty text box.
   private mutating func draw_box(_ box: CellArea)
   {
      let size = ScreenFont.CELL
      let area = CellArea(box.x * size, box.y * size, box.w * size, box.h * size)
      image.fill(area, ScreenText.BOX_FRAME.expanded)
      image.fill(CellArea(area.x + 1, area.y + 1, area.w - 2, area.h - 2), ScreenText.BOX_FILL.expanded)
   }

   /// A page of credits.
   mutating func print_credits(_ heading: String, _ names: String)
   {
      print(heading, ScreenText.CREDITS_COLUMN, ScreenText.HEADING_ROW, .center, style: ScreenText.HEADING_STYLE)
      print(names, ScreenText.CREDITS_COLUMN, ScreenText.NAMES_ROW, .center)
   }

   /// A text in the text box of a cutscene.
   mutating func print_in_box(_ text: String)
   {
      let box = ScreenText.BOX
      draw_box(box)
      print(text, box.x + ScreenText.BOX_TEXT_COLUMN, box.y + 1, is_opaque: true, end: box.x + box.w - 1)
   }
}
