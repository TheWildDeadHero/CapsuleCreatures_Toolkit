/// Draws a text box style on the console's screen.
struct TextBoxPicture
{
   /// The screen in cells.
   static let SCREEN = (w: 30, h: 20)

   /// Frame tiles in a row.
   static let FRAME_COLUMNS = 3

   /// Pixels of a drawn frame's line: an outer and an inner one.
   private static let LINE_PIXELS = 2

   /// Pixels between two steps of the arrow in their strip.
   private static let STRIP_GAP = 2

   private let style: JsonObject
   private let source: AssetSource

   init(_ style: JsonObject, _ source: AssetSource)
   {
      self.style = style
      self.source = source
   }

   // -- colors -------------------------------------------------------------------------------------------------------

   /// The entries and colors the style's text is drawn in: the colors it stores, else those of its preview.
   var pens: TextPens { pens(TextBoxStyles.palette(style, .window)) }

   /// The colors of the frame's own bank, else the window's.
   var frame_pens: TextPens { TextBoxStyles.palette(style, .frame).map { pens($0) } ?? pens }

   private func pens(_ stored: [String]?) -> TextPens
   {
      var colors = TextPens.DEFAULT_COLORS
      var given = TextBoxStyles.preview(style).texts("colors")

      if let stored
      {
         // The backdrop isn't part of a stored palette.
         given = [given.first ?? colors[0].manifest_text] + stored
      }

      for (index, text) in given.prefix(colors.count).enumerated()
      {
         colors[index] = TextBoxPicture.color(text) ?? colors[index]
      }

      return TextPens(ink: TextBoxStyles.number(style, "ink"), shadow: TextBoxStyles.number(style, "shadow"),
                      background: TextBoxStyles.number(style, "background"), colors: colors)
   }

   private static func color(_ text: String) -> Color8?
   {
      return Color8(manifest: .string("#" + text.trimmed.drop { $0 == "#" }))
   }

   // -- the frame ----------------------------------------------------------------------------------------------------

   /// The frame's cells and the tile each shows: a ring around the window and its padding. The window's own cells and
   /// those left of or above the map are left out.
   static func frame_cells(_ style: JsonObject) -> [Cell: Int]
   {
      func window(_ key: String) -> Int { TextBoxStyles.number(style, key) }
      func pad(_ key: String) -> Int { TextBoxStyles.number(style, key, .frame) }

      let inside = CellArea(window("x"), window("y"), window("width"), window("height"))
      let (left, top) = (inside.x - pad("pad_left") - 1, inside.y - pad("pad_top") - 1)
      let (right, bottom) = (inside.x + inside.w + pad("pad_right"), inside.y + inside.h + pad("pad_bottom"))
      var cells: [Cell: Int] = [:]

      for y in max(0, top)...max(0, bottom) where y <= bottom
      {
         for x in max(0, left)...max(0, right) where x <= right && !inside.contains(Cell(x, y))
         {
            cells[Cell(x, y)] = part(y, top, bottom) * FRAME_COLUMNS + part(x, left, right)
         }
      }

      return cells
   }

   /// Which of three tiles a cell shows along one axis.
   private static func part(_ place: Int, _ first: Int, _ last: Int) -> Int
   {
      return place == first ? 0 : place == last ? FRAME_COLUMNS - 1 : 1
   }

   /// The frame's nine tiles side by side as palette entries: its picture, or two drawn lines.
   private var frame_art: IndexedImage
   {
      let side = TextBoxRules.FRAME_PIXELS
      let path = TextBoxStyles.frame_image(style) ?? TextBoxStyles.preview(style).text("frame_image")

      if let path, !path.isEmpty, let image = try? PngFile.read_indices(Files.join(source.folder, path)),
         (image.w, image.h) == (side, side)
      {
         return image
      }

      let lines = TextBoxStyles.frame_entries(style)
      let fill = TextBoxStyles.number(style, "background")

      // The entry depends on how far a pixel is from the outside.
      let entries = (0..<side * side).map { at -> UInt8 in
         let (x, y) = (at % side, at / side)
         let distance = min(x, y, side - 1 - x, side - 1 - y)
         return UInt8(truncatingIfNeeded: distance < TextBoxPicture.LINE_PIXELS ? lines[distance] : fill)
      }

      return IndexedImage(w: side, h: side, indices: entries)
   }

   /// Draws the frame on a picture of the screen.
   func draw_frame(on screen: inout PixelImage)
   {
      guard style.has(TextBoxField.Group.frame.rawValue) else
      {
         return
      }

      let tile = TextWindowRules.TILE
      let (art, pens) = (frame_art, frame_pens)

      for (cell, part) in TextBoxPicture.frame_cells(style)
      {
         let first = (part / TextBoxPicture.FRAME_COLUMNS * art.w + part % TextBoxPicture.FRAME_COLUMNS) * tile

         for pixel in 0..<tile * tile
         {
            let entry = Int(art.indices[first + pixel / tile * art.w + pixel % tile])

            if entry != 0
            {
               screen.put(cell.x * tile + pixel % tile, cell.y * tile + pixel / tile, pens.color(entry))
            }
         }
      }
   }

   // -- the box ------------------------------------------------------------------------------------------------------

   /// The box on a screen, with the pixels of its window.
   /// - Parameter pixels: the palette entry of each pixel, rows of a width; nil for an empty window.
   func screen(_ pixels: [UInt8]?, width: Int = 0) -> PixelImage
   {
      let tile = TextWindowRules.TILE
      let pens = pens
      var screen = PixelImage(w: TextBoxPicture.SCREEN.w * tile, h: TextBoxPicture.SCREEN.h * tile, fill: pens.color(0))
      draw_frame(on: &screen)
      let window = CellArea(TextBoxStyles.number(style, "x") * tile, TextBoxStyles.number(style, "y") * tile,
                            TextBoxStyles.number(style, "width") * tile, TextBoxStyles.number(style, "height") * tile)
      screen.fill(window, pens.color(pens.background))
      TextBoxPicture.draw(pixels ?? [], width: width, window.x, window.y, pens, on: &screen)
      return screen
   }

   /// Draws a window's pixels on a screen.
   static func draw(_ pixels: [UInt8], width: Int, _ x: Int, _ y: Int, _ pens: TextPens, on screen: inout PixelImage)
   {
      for (at, entry) in pixels.enumerated()
      {
         screen.put(x + at % width, y + at / width, pens.color(Int(entry)))
      }
   }

   /// The steps of the arrow's picture side by side, in the window's colors; nil without one that compiles.
   var arrow_strip: PixelImage?
   {
      guard let arrow = TextBoxStyles.settings(style, source).arrow_image else
      {
         return nil
      }

      let pens = pens
      let step_width = arrow.image.w + TextBoxPicture.STRIP_GAP
      var strip = PixelImage(w: arrow.steps.count * step_width - TextBoxPicture.STRIP_GAP, h: arrow.height,
                             fill: pens.color(0))

      for (index, first) in arrow.steps.enumerated()
      {
         strip.fill(CellArea(index * step_width, 0, arrow.image.w, arrow.height), pens.color(pens.background))
         let rows = arrow.image.indices.dropFirst(first * arrow.image.w).prefix(arrow.height * arrow.image.w)

         for (at, entry) in rows.enumerated() where entry != 0
         {
            strip.put(index * step_width + at % arrow.image.w, at / arrow.image.w, pens.color(Int(entry)))
         }
      }

      return strip
   }
}
