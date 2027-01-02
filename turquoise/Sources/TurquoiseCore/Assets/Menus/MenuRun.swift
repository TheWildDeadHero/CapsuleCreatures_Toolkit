/// A menu run over the keys of its preview, with every display frame's picture.
struct MenuRun
{
   /// A display frame.
   struct Frame
   {
      /// The window's palette entries.
      let pixels: [UInt8]

      /// The option under the cursor, and the first one shown.
      let cursor: Int
      let scroll: Int

      /// A list's arrows, or nil.
      let arrows: MenuArrows.State?
   }

   /// Most display frames of a run: a minute.
   private static let MAX_FRAMES = 3600

   /// Display frames kept after the answer.
   private static let AFTER_ANSWER = 1

   /// The size of a drawn arrow, and its distance from the window.
   private static let ARROW_HALF = 3
   private static let ARROW_HEIGHT = 4
   private static let ARROW_GAP = 1

   /// The style with the window the menu opened in.
   let style: JsonObject

   /// The window's size in pixels.
   let w: Int
   let h: Int

   /// The display frames; the first is the menu as it opens.
   private(set) var frames: [Frame] = []

   /// What happened, with the display frame.
   private(set) var events: [(frame: Int, text: String)] = []

   /// Opens a style's menu.
   /// - Parameter items: the options' codes.
   init(_ style: JsonObject, _ items: [[Int]], _ font: CompiledFont, _ source: AssetSource,
        placeholders: [Int: [Int]] = [:], _ rules: TextWindowRules) throws
   {
      let preview = MenuPreview(style)
      let options = MenuRun.options(style, preview, items, font)
      self.style = MenuRun.fitted(style, preview, options, font)
      let window = TextWindow(TextBoxStyles.settings(self.style, source), font, placeholders: placeholders, rules)
      (w, h) = (window.width, window.height)

      var frame = 0
      var noted: [(frame: Int, text: String)] = []
      let menu = Menu(window, style, options) { noted.append((frame, "sound \($1) (\($0.rawValue))")) }
      var arrows = menu.is_list && MenuField.find(MenuStyles.ARROW_SPRITE)?.value(in: style).is_truthy == true
         ? MenuArrows(style) : nil
      var pad = KeyPad(first: preview.first_repeat, next: preview.next_repeat)
      var (answer, after): (Menu.Answer?, Int) = (nil, 0)
      frames = [Frame(pixels: window.pixels, cursor: menu.cursor, scroll: menu.scroll, arrows: arrows?.state)]

      for held in try KeyScript.frames(preview.script).prefix(MenuRun.MAX_FRAMES) where after <= MenuRun.AFTER_ANSWER
      {
         frame += 1
         let keys = pad.read(held)

         if answer == nil
         {
            answer = menu.update(keys)
            answer.map { noted.append((frame, MenuRun.words(for: $0))) }
         }
         else
         {
            after += 1
         }

         arrows?.update(scroll: menu.scroll, last: menu.last_scroll)
         frames.append(Frame(pixels: window.pixels, cursor: menu.cursor, scroll: menu.scroll, arrows: arrows?.state))
      }

      events = noted
   }

   private static func words(for answer: Menu.Answer) -> String
   {
      switch answer
      {
         case .closed: return "cancel"
         case .chose(let option): return "chose option \(option)"
      }
   }

   /// What the previewed kind of menu shows.
   private static func options(_ style: JsonObject, _ preview: MenuPreview, _ items: [[Int]],
                               _ font: CompiledFont) -> Menu.Options
   {
      var options = Menu.Options(items: items, cursor: preview.cursor, cancel: preview.cancel)

      switch preview.kind
      {
         case .grid:
            let widest = items.map { TextWidth.line($0, font) }.max() ?? 0
            options.columns = max(preview.columns, 1)
            options.option_width = preview.option_width != 0 ? preview.option_width
               : cells(MenuStyles.number(style, "option_x") + widest) * TextWindowRules.TILE

         case .list:
            options.shown = preview.shown

         case .column, .yes_no:
            break
      }

      return options
   }

   /// The cells that so many pixels need.
   private static func cells(_ pixels: Int) -> Int { (pixels + TextWindowRules.TILE - 1) / TextWindowRules.TILE }

   /// The style with the window of the preview: its own, or one as large as the options need.
   private static func fitted(_ style: JsonObject, _ preview: MenuPreview, _ options: Menu.Options,
                              _ font: CompiledFont) -> JsonObject
   {
      let fitted = style.copy()
      let window = fitted.child_or_new(TextBoxField.Group.window.rawValue)
      preview.x.map { window["x"] = .int($0) }
      preview.y.map { window["y"] = .int($0) }
      let count = options.items.count

      guard preview.fits, count > 0 else
      {
         return fitted
      }

      let is_grid = options.columns > 1
      let rows = !is_grid && options.shown > 0 && options.shown < count
         ? options.shown : (count + options.columns - 1) / options.columns
      let widest = options.items.map { TextWidth.line($0, font) }.max() ?? 0
      let across = MenuStyles.number(style, "option_x") + (is_grid ? options.option_width * options.columns : widest)
      let down = MenuStyles.number(style, "top") + rows * max(MenuStyles.number(style, "row_height"), font.line_height)
      window["width"] = .int(max(1, cells(across)))
      window["height"] = .int(max(1, cells(down)))
      return fitted
   }

   /// A line about what happened.
   var summary: String
   {
      let said = events.map { "\($0.frame): \($0.text)" }.joined(separator: "; ")
      return "\(frames.count - 1) frames; " + (said.isEmpty ? "nothing happened" : said)
   }

   /// A display frame on the console's screen. Triangles stand for a list's arrows.
   func screen(_ number: Int, _ source: AssetSource) -> PixelImage
   {
      let tile = TextWindowRules.TILE
      let picture = TextBoxPicture(style, source)
      let pens = picture.pens
      let frame = frames[min(max(number, 0), frames.count - 1)]
      let (x, y) = (TextBoxStyles.number(style, "x") * tile, TextBoxStyles.number(style, "y") * tile)
      var screen = PixelImage(w: TextBoxPicture.SCREEN.w * tile, h: TextBoxPicture.SCREEN.h * tile, fill: pens.color(0))
      picture.draw_frame(on: &screen)
      TextBoxPicture.draw(frame.pixels, width: w, x, y, pens, on: &screen)

      if let arrows = frame.arrows
      {
         let (middle, color) = (x + w / 2, pens.color(pens.ink))

         if arrows.shows_up
         {
            let top = y - MenuRun.ARROW_GAP - MenuRun.ARROW_HEIGHT + arrows.up
            MenuRun.draw_arrow(middle, top, points_up: true, color, on: &screen)
         }

         if arrows.shows_down
         {
            MenuRun.draw_arrow(middle, y + h + MenuRun.ARROW_GAP + arrows.down, points_up: false, color, on: &screen)
         }
      }

      return screen
   }

   private static func draw_arrow(_ x: Int, _ y: Int, points_up: Bool, _ color: Color8, on screen: inout PixelImage)
   {
      for row in 0..<ARROW_HEIGHT
      {
         let half = min(ARROW_HALF, points_up ? row : ARROW_HEIGHT - 1 - row)
         screen.fill(CellArea(x - half, y + row, half + half + 1, 1), color)
      }
   }
}
