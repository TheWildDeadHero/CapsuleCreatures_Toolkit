/// What the engine would refuse or draw wrongly of a text box style.
enum TextBoxCheck
{
   /// What messages about something the engine refuses begin with.
   static let ERROR = "error: "
   static let WARNING = "warning: "

   /// Cells across and down a layer's map.
   private static let MAP_CELLS = 32
   private static let LAYERS = 4
   private static let BANKS = 16
   private static let FRAME_TILES = 9
   private static let LAST_TILE = 1023

   /// Checks a style.
   /// - Parameters:
   ///   - font: its font, or nil when it can't be read.
   ///   - keys: the fonts the manifest has; nil: they aren't looked for.
   static func problems(_ style: JsonObject, _ source: AssetSource, font: CompiledFont?, keys: [String]?,
                        _ rules: TextWindowRules) -> [String]
   {
      var problems: [String] = []

      do
      {
         _ = try TextBoxStyles.compile(style, source)
      }
      catch
      {
         problems.append(ERROR + words(for: error))
      }

      problems += keys.map { fonts(style, $0) } ?? []
      problems += places(style, rules)
      problems += font.map { lines(style, source, $0) } ?? []
      return problems + MenuStyles.problems(style, font)
   }

   private static func fonts(_ style: JsonObject, _ keys: [String]) -> [String]
   {
      var problems: [String] = []

      if !style["font"].is_truthy
      {
         problems.append("\(ERROR)the style names no font (\"font\": a font asset of the manifest)")
      }
      else if !keys.contains(style["font"].words)
      {
         problems.append("\(ERROR)font \(JsonText.repr(style["font"])) is no font asset of this manifest")
      }

      return problems + TextBoxStyles.control_fonts(style).sorted { $0.number < $1.number }.compactMap { number, font in
         keys.contains(font) ? nil
            : "\(ERROR)Font control \(number): \(JsonText.repr(font)) is no font asset of this manifest"
      }
   }

   /// Whether the window, its tiles and its frame lie where the hardware has room for them.
   private static func places(_ style: JsonObject, _ rules: TextWindowRules) -> [String]
   {
      func window(_ key: String) -> Int { TextBoxStyles.number(style, key) }

      var problems: [String] = []
      let area = CellArea(window("x"), window("y"), window("width"), window("height"))
      let cells = area.w * area.h
      let screen = TextBoxPicture.SCREEN

      func refuse(_ is_wrong: Bool, _ message: String) { problems += is_wrong ? [message] : [] }

      refuse(cells > rules.max_tiles,
             "\(ERROR)the window covers \(cells) cells; a window has \(rules.max_tiles) tiles " +
                                      "(window::kMaxTiles)")
      refuse(cells == 0, "\(ERROR)the window has no cells")
      refuse(window("bg") >= LAYERS, "\(ERROR)layer \(window("bg")): there are \(LAYERS)")
      refuse(window("palette_bank") >= BANKS,
             "\(ERROR)palette bank \(window("palette_bank")): a map cell names 0-\(BANKS - 1)")
      let frame_bank = TextBoxStyles.number(style, "palette_bank", .frame)
      refuse(frame_bank >= BANKS, "\(ERROR)frame palette bank \(frame_bank): 0-\(BANKS - 1)")
      let last = window("first_tile") + max(cells, 1) - 1
      refuse(last > LAST_TILE, "\(ERROR)the window's tiles end at \(last); a map cell names tiles 0-\(LAST_TILE)")
      refuse(TextBoxStyles.number(style, "first_tile", .frame) + FRAME_TILES - 1 > LAST_TILE,
             "\(ERROR)the frame's tiles end past \(LAST_TILE)")
      refuse(max(area.x + area.w, area.y + area.h) > MAP_CELLS,
             "\(ERROR)the window leaves the layer's \(MAP_CELLS)x\(MAP_CELLS) map")

      let ring = style.has(TextBoxField.Group.frame.rawValue)
         ? Array(TextBoxPicture.frame_cells(style).keys) : []
      refuse(ring.contains { $0.x >= screen.w || $0.y >= screen.h } || area.x + area.w > screen.w ||
             area.y + area.h > screen.h, "\(WARNING)the box reaches past the \(screen.w)x\(screen.h)-cell screen")
      refuse(ring.contains { max($0.x, $0.y) >= MAP_CELLS }, "\(ERROR)the frame leaves the layer's map")
      return problems
   }

   /// Whether the lines and the arrow fit into the window.
   private static func lines(_ style: JsonObject, _ source: AssetSource, _ font: CompiledFont) -> [String]
   {
      var problems: [String] = []
      let settings = TextBoxStyles.settings(style, source)
      let height = settings.height * TextWindowRules.TILE
      let last_line = settings.top + max(settings.lines - 1, 0) * font.line_height
      let reached = last_line + font.inked_rows

      if reached > height
      {
         problems.append("\(WARNING)\(settings.lines) lines of \(font.line_height) pixels from \(settings.top) reach " +
                         "pixel row \(reached); the window is \(height) high (the last line is cut)")
      }

      if settings.left >= settings.width * TextWindowRules.TILE
      {
         problems.append("\(ERROR)the text starts past the window's right edge")
      }

      if let arrow = settings.arrow_image, last_line + arrow.height > height
      {
         problems.append("\(WARNING)the arrow image (\(arrow.height) rows) at the last line reaches past the " +
                         "window's " +
                         "\(height) pixel rows (cut)")
      }

      return problems
   }
}

extension CompiledFont
{
   /// How many rows of a line its glyphs really draw in.
   var inked_rows: Int
   {
      // The type is given: without it, newer compilers take the optional of `lastIndex` for the closure's own.
      let inked = glyphs.values.map { glyph -> Int in (glyph.pixels.lastIndex { $0 != 0 } ?? -w) / w + 1 }
      return min(inked.max() ?? 0, drawn_rows)
   }
}
