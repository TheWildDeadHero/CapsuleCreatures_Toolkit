/// The palette entries a text window draws in, with the palette's colors.
struct TextPens
{
   /// The first colors of the palette of previews without a style; the others are black: the backdrop, white, dark
   /// gray, light gray, and the two lines of a frame.
   private static let FIRST_COLORS = [Color8(40, 48, 64), Color8(248, 248, 248), Color8(96, 96, 96),
                                      Color8(208, 208, 200), Color8(48, 64, 96), Color8(144, 176, 216)]
   static let BLACK = Color8(0, 0, 0)

   /// The palette of previews without a style.
   static let DEFAULT_COLORS = FIRST_COLORS +
      Array(repeating: BLACK, count: TilesetCompiler.BANK_COLORS - FIRST_COLORS.count)

   /// Dark letters with a light shadow on white.
   static let PREVIEW = TextPens(ink: 2, shadow: 3, background: 1)

   var ink = 1
   var shadow = 2
   var background = 0
   var colors = DEFAULT_COLORS

   func color(_ entry: Int) -> Color8 { colors.indices.contains(entry) ? colors[entry] : TextPens.BLACK }

   /// The entry of a glyph's pixel: only letters and shadows have one of their own.
   func entry(_ pixel: UInt8) -> Int
   {
      return pixel == CompiledFont.INK ? ink : pixel == CompiledFont.SHADOW ? shadow : background
   }
}

// How the engine's text windows use a font.
extension CompiledFont
{
   /// Pixel values of letters and their shadows.
   static let INK: UInt8 = 1
   static let SHADOW: UInt8 = 2

   /// Pixels the pen moves after a glyph.
   func advance(_ code: Int) -> Int { codes.contains(code) ? width(code) + letter_spacing : 0 }

   /// The rows of a glyph a window draws.
   var drawn_rows: Int { (1..<h).contains(glyph_height) ? glyph_height : h }

   /// The columns of a glyph a window draws.
   func drawn_columns(_ code: Int) -> Int { min(width(code), w) }

   /// Pixels the pen moves after a glyph when it has to move a least number.
   func advance(_ code: Int, least: Int) -> Int { least == 0 ? advance(code) : max(width(code), least) }
}

/// Walks and draws the lines of a text as the engine's windows type them.
enum TextPicture
{
   /// Goes along a screen's lines.
   /// - Parameters:
   ///   - glyph: called with a code and its place from the text's start.
   ///   - clear: called with a place and the pixels cleared from it.
   static func walk(_ font: CompiledFont, _ screen: [TextScreens.Line], _ pens: TextPens = TextPens(),
                    glyph: (_ code: Int, _ x: Int, _ y: Int, TextPens) -> Void,
                    clear: (_ x: Int, _ y: Int, _ width: Int, TextPens) -> Void)
   {
      var pens = pens
      var (x, y, least) = (0, 0, 0)

      for (number, line) in screen.enumerated()
      {
         if number > 0
         {
            (x, y) = (0, y + font.line_height)
         }

         for item in line
         {
            switch item
            {
               case .glyph(let code):
                  glyph(code, x, y, pens)
                  x += font.advance(code, least: least)
                  let gap = least - font.width(code)

                  if least > 0, gap > 0
                  {
                     clear(x - gap, y, gap, pens)
                  }

               case .across(let place): x = place
               case .down(let place): y = place

               case .clear(let width):
                  if width > 0
                  {
                     clear(x, y, width, pens)
                     x += width
                  }

               case .clear_to(let place):
                  if place > x
                  {
                     clear(x, y, place - x, pens)
                     x = place
                  }

               case .spacing(let pixels): least = pixels
               case .ink(let entry): pens.ink = entry
               case .shadow(let entry): pens.shadow = entry
               case .background(let entry): pens.background = entry
            }
         }
      }
   }

   /// Draws one glyph. Entry 0 is never written.
   static func draw(_ font: CompiledFont, _ code: Int, _ x: Int, _ y: Int, _ pens: TextPens, on image: inout PixelImage)
   {
      guard let glyph = font.glyphs[code] else
      {
         return
      }

      for row in 0..<font.drawn_rows
      {
         for column in 0..<font.drawn_columns(code)
         {
            let entry = pens.entry(glyph.pixels[row * font.w + column])

            if entry != 0
            {
               image.put(x + column, y + row, pens.color(entry))
            }
         }
      }
   }

   /// Draws a screen's lines from a place, on what is there.
   static func draw(_ font: CompiledFont, _ screen: [TextScreens.Line], _ x: Int, _ y: Int, _ pens: TextPens,
                    on image: inout PixelImage)
   {
      var drawn = image

      walk(font, screen, pens, glyph: { code, across, down, pens in
         draw(font, code, x + across, y + down, pens, on: &drawn)
      }, clear: { across, down, width, pens in
         if pens.background != 0
         {
            drawn.fill(CellArea(x + across, y + down, width, font.drawn_rows), pens.color(pens.background))
         }
      })

      image = drawn
   }

   /// How far right a line and how far down a screen reach, in pixels.
   static func size(_ font: CompiledFont, _ screen: [TextScreens.Line]) -> (w: Int, h: Int)
   {
      var (w, h) = (1, screen.count * font.line_height)

      for line in screen
      {
         walk(font, [line], glyph: { code, x, _, _ in w = max(w, x + font.advance(code)) },
              clear: { x, _, width, _ in w = max(w, x + width) })
      }

      walk(font, screen, glyph: { _, _, y, _ in h = max(h, y + font.line_height) }, clear: { _, _, _, _ in })
      return (w, h)
   }

   /// A whole text on one picture, for previews of fonts: page breaks and prompts start lines.
   static func whole(_ font: CompiledFont, _ codes: [Int], _ pens: TextPens, margin: Int = 0,
                     placeholders: [Int: [Int]] = [:]) -> PixelImage
   {
      let flat = codes.map { [TextFormat.PAGE_BREAK, TextFormat.PROMPT].contains($0) ? TextFormat.NEWLINE : $0 }
      let screen = TextScreens(flat, lines: flat.count + 1, placeholders: placeholders).screens.last ?? [[]]
      let size = size(font, screen)
      var image = PixelImage(w: size.w + margin + margin, h: size.h + margin + margin,
                             fill: pens.color(pens.background))
      draw(font, screen, margin, margin, pens, on: &image)
      return image
   }
}
