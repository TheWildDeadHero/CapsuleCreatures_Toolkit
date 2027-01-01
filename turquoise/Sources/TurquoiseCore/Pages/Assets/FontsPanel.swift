/// The fonts an asset manifest reaches: their glyphs, drawn pixel by pixel, their measures, and a text in them.
final class FontsPanel: AssetPanel
{
   enum Key
   {
      static let GLYPHS = "glyphs"
      static let PIXELS = "glyph pixels"
      static let PREVIEW = "font preview"
   }

   /// What a glyph's pixels can be, by their digits.
   private static let PIXEL_NAMES = ["Transparent", "Letter", "Shadow", "Fill"]
   private static let PIXEL_COLORS = [Color8(232, 232, 236), Color8(40, 40, 48), Color8(150, 150, 160),
                                      Color8(255, 255, 255)]

   /// The colors of pixels a window never draws.
   private static let UNUSED_COLORS = [Color8(202, 202, 205), Color8(35, 35, 42), Color8(130, 130, 139),
                                       Color8(222, 222, 222)]
   private static let EDIT_ZOOM = 16
   private static let ICON_ZOOM = 2
   private static let PREVIEW_ZOOM = 3
   private static let PREVIEW_MARGIN = 2
   private static let GRID_WIDTH = 320.0
   private static let SETTINGS_WIDTH = 330.0
   private static let MISSING_SHOWN = 80
   private static let SAMPLE = "The quick brown fox jumps over the lazy dog."

   private var path: String?
   private var key: String?

   /// The digit strokes paint.
   private var pixel = 1
   private var sample = SAMPLE

   /// The glyph's rows while a stroke is painted.
   private var stroke: [String]?

   private var fonts: [(label: String, path: String)] { AssetTables.fonts(project) }

   /// The font shown, or nil.
   private var font: Document? { path.flatMap { try? workspace.font($0) } }

   override var document: Document { font ?? project.document }

   private func pick_font(_ next: String)
   {
      (path, key, stroke) = (next, nil, nil)
      refresh()
   }

   private func edit(_ label: String, _ work: (Document) throws -> Void) -> Bool
   {
      return font.map { font in change(label, in: font) { try work(font) } } ?? false
   }

   // -- glyphs -------------------------------------------------------------------------------------------------------

   private func add()
   {
      if let new = ask("New glyph", "Character, or # and the name of a glyph of the code page:"),
         edit("Add glyph", { try FontEdits.add_glyph($0, new) })
      {
         key = new
         refresh()
      }
   }

   private func remove(_ key: String)
   {
      if edit("Remove glyph", { try FontEdits.remove_glyph($0, key) })
      {
         self.key = nil
         refresh()
      }
   }

   private func paint(_ x: Int, _ y: Int)
   {
      guard var rows = stroke, rows.indices.contains(y), (0..<rows[y].count).contains(x) else
      {
         return
      }

      var row = Array(rows[y])
      row[x] = Character(String(pixel))
      rows[y] = String(row)
      stroke = rows
      refresh()
   }

   private func handle(_ event: PixelPicture.Event, _ glyph: GlyphRow)
   {
      switch event
      {
         case .press(_, let x, let y):
            stroke = glyph.rows
            paint(x, y)

         case .drag(let x, let y):
            paint(x, y)

         case .release:
            let rows = stroke
            stroke = nil

            if let rows, rows != glyph.rows
            {
               _ = edit("Paint glyph") { try FontEdits.set_rows($0, glyph.key, rows) }
            }

            refresh()

         case .hover, .leave, .key:
            break
      }
   }

   /// A glyph's pixels; those a window doesn't draw are darker.
   private static func image(_ rows: [String], width: Int, drawn_rows: Int) -> PixelImage
   {
      var image = PixelImage(w: max(1, rows.first?.count ?? 0), h: max(1, rows.count), fill: PIXEL_COLORS[0])

      for (y, row) in rows.enumerated()
      {
         for (x, digit) in row.enumerated()
         {
            let value = min(digit.wholeNumberValue ?? 0, PIXEL_COLORS.count - 1)
            image.put(x, y, (x < width && y < drawn_rows ? PIXEL_COLORS : UNUSED_COLORS)[value])
         }
      }

      return image
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let fonts = fonts
      path = AssetPanel.kept(path, in: fonts.map(\.path))

      guard let path else
      {
         return .label("This manifest names no font with glyphs of different widths, as an asset or in a text table.",
                       .muted)
      }

      let names = fonts.map { "\($0.label) (\(Files.name(of: $0.path)))" }
      let shown = fonts.firstIndex { $0.path == path }.map { names[$0] }
      let choice = Node.choice("Font", names, shown) { [weak self] name in
         names.firstIndex(of: name).map { self?.pick_font(fonts[$0].path) }
      }

      do
      {
         let font = try workspace.font(path)
         let rows = FontEdits.glyph_rows(font, project.page)
         key = AssetPanel.kept(key, in: rows.map(\.key))
         let glyph = rows.first { $0.key == key }
         return .split(is_horizontal: true,
                       .column(choice, grid(font, rows)).with(width: FontsPanel.GRID_WIDTH),
                       editor(font, glyph).with(fills: true),
                       settings(font, rows.count).with(width: FontsPanel.SETTINGS_WIDTH))
      }
      catch
      {
         return .column(choice, .label(words(for: error), .error))
      }
   }

   private func grid(_ font: Document, _ rows: [GlyphRow]) -> Node
   {
      let drawn_rows = FontEdits.drawn_rows(font)
      let items = rows.map { row in
         let image = FontsPanel.image(row.rows, width: row.width, drawn_rows: drawn_rows)
         return Gallery.Item(id: row.key, image: image.scaled(image.w * FontsPanel.ICON_ZOOM,
                                                              image.h * FontsPanel.ICON_ZOOM))
      }
      return Node(.gallery(Gallery(items: items, selected: key) { [weak self] in
         self?.key = $0
         self?.refresh()
      })).with(key: Key.GLYPHS, fills: true)
   }

   private func editor(_ font: Document, _ glyph: GlyphRow?) -> Node
   {
      let buttons = Node.row(.button("Add glyph...") { [weak self] in self?.add() },
                             .button("Remove glyph") { [weak self] in glyph.map { self?.remove($0.key) } }
                                .with(enabled: glyph != nil))

      guard let glyph else
      {
         return .column(.label("The font has no glyphs yet."), buttons)
      }

      let drawn_rows = FontEdits.drawn_rows(font)
      let image = FontsPanel.image(stroke ?? glyph.rows, width: glyph.width, drawn_rows: drawn_rows)
      var picture = PixelPicture(image, zoom: FontsPanel.EDIT_ZOOM)
      picture.line_step = 1
      picture.picks_pixel = true
      picture.frames = [CellArea(0, 0, min(glyph.width, image.w), drawn_rows)]
      picture.on_event = { [weak self] in self?.handle($0, glyph) }
      let code = glyph.code.map { "code \($0)" } ?? "the code page has no code for it"

      return .column(
         .label("\(glyph.key)   \(code)"),
         .choice("Paint", FontsPanel.PIXEL_NAMES, FontsPanel.PIXEL_NAMES[pixel]) { [weak self] in
            self?.pixel = FontsPanel.PIXEL_NAMES.firstIndex(of: $0) ?? 1
            self?.refresh()
         },
         .scroll(Node(.picture(picture)).with(key: Key.PIXELS)).with(fills: true),
         .label("The frame shows what is drawn: as wide as the pen moves, and as high as the glyph height.", .muted),
         .row(.number("Width", glyph.width, 0...FontCompiler.MAX_METRIC) { [weak self] width in
                 _ = self?.edit("Glyph width") { try FontEdits.set_width($0, glyph.key, width) }
              }.with(tip: "Pixels the pen moves for this glyph"),
              buttons))
   }

   private func metric(_ label: String, _ metric: FontEdits.Metric, _ value: Int, most: Int, _ tip: String) -> Node
   {
      return .number(label, value, 0...most) { [weak self] value in
         _ = self?.edit(label) { try FontEdits.set_metric($0, metric, value) }
      }.with(tip: tip)
   }

   private func settings(_ font: Document, _ count: Int) -> Node
   {
      let (w, h) = FontEdits.cell(font)
      let most = FontCompiler.MAX_METRIC
      let missing = FontEdits.missing_characters(font, project.page).joined()
      let widths = Array(stride(from: FontCompiler.WIDTH_STEP, through: FontCompiler.MAX_CELL,
                                by: FontCompiler.WIDTH_STEP)).map(String.init)

      let measures: [Node] = [
         .choice("Cell width", widths, String(w)) { [weak self] width in
            _ = self?.edit("Cell") { try FontEdits.set_cell($0, Int(width) ?? w, h) }
         },
         .number("Cell height", h, 1...FontCompiler.MAX_CELL) { [weak self] height in
            _ = self?.edit("Cell") { try FontEdits.set_cell($0, w, height) }
         },
         metric("Line height", .line_height, font.data.integer("line_height") ?? h, most: most,
                "Pixels from a line to the next"),
         metric("Letter spacing", .letter_spacing, font.data.integer("letter_spacing") ?? 0, most: most,
                "Pixels between two glyphs"),
         metric("Glyph height", .glyph_height, FontEdits.glyph_height(font), most: h,
                "The rows of a glyph a window draws; 0: the whole cell"),
      ]

      return .column(measures + [
         verdict(font, count),
         .label("Characters of the code page without a glyph: " +
                (missing.isEmpty ? "none" : String(missing.prefix(FontsPanel.MISSING_SHOWN))), .muted),
         .text("Preview text", sample) { [weak self] in
            self?.sample = $0
            self?.refresh()
         },
         preview(font)])
   }

   private func verdict(_ font: Document, _ count: Int) -> Node
   {
      do
      {
         _ = try FontEdits.compile(font, project.page)
         return .label("Compiles for the code page \(project.page.id): \(count) glyphs.")
      }
      catch
      {
         return .label("Does not compile: \(words(for: error))", .error)
      }
   }

   private func preview(_ font: Document) -> Node
   {
      let pieces = project.page.pieces(of: sample)
      let missing = pieces.filter { $0.codes == nil }.map(\.text)

      guard missing.isEmpty else
      {
         return .label("No preview: the code page has no \(missing.distinct().joined(separator: " "))", .error)
      }

      guard let compiled = try? FontEdits.compile(font, project.page) else
      {
         return .label("No preview until the font compiles.", .muted)
      }

      let image = TextPicture.whole(compiled, pieces.flatMap { $0.codes ?? [] }, .PREVIEW,
                                    margin: FontsPanel.PREVIEW_MARGIN)
      return .scroll(Node(.picture(PixelPicture(image, zoom: FontsPanel.PREVIEW_ZOOM))).with(key: Key.PREVIEW))
         .with(fills: true)
   }
}
