/// A glyph of a font as the editor shows it.
struct GlyphRow
{
   /// Its character, or "#" and a named glyph of the code page.
   let key: String

   /// Its code in the page, or nil when the page has none for it.
   let code: Int?

   /// Pixels the pen moves for it.
   let width: Int

   /// Its rows of pixel digits.
   let rows: [String]
}

/// Reads and changes a font whose glyphs have widths of their own. Run the changes inside an edit of its document.
enum FontEdits
{
   /// The numbers `set_metric` sets.
   enum Metric: String, CaseIterable
   {
      case line_height, letter_spacing, glyph_height
   }

   private static let GLYPHS = "glyphs"
   private static let CELL = "cell"
   private static let WIDTH = "width"
   private static let ROWS = "rows"
   private static let BLANK = String(FontCompiler.PIXEL_DIGITS.prefix(1))

   /// Opens a font; saving it keeps the file's layout.
   static func open(_ path: String) throws -> Document
   {
      do
      {
         return try Document.open(path, schema: FontCompiler.SCHEMA, keeps_layout: true)
      }
      catch
      {
         throw DocumentError("cannot read \(path): \(words(for: error))")
      }
   }

   /// The font as the engine compiles it for a code page, unsaved changes included.
   static func compile(_ font: Document, _ page: CodePage) throws -> CompiledFont
   {
      do
      {
         return try FontCompiler.compile(.object(font.data), page, Files.name(of: font.path))
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// The font's cell, in pixels.
   static func cell(_ font: Document) -> (w: Int, h: Int)
   {
      let cell = font.data.array(CELL)?.integers ?? []
      return cell.count > 1 ? (cell[0], cell[1]) : (0, 0)
   }

   private static func glyphs(_ font: Document) -> JsonObject { font.data.child(GLYPHS) ?? JsonObject() }

   /// The font's glyphs by code; those without one come last, as the file has them.
   static func glyph_rows(_ font: Document, _ page: CodePage) -> [GlyphRow]
   {
      let width = cell(font).w
      let rows = glyphs(font).entries.map { key, glyph in
         GlyphRow(key: key, code: FontCompiler.code(of: key, page), width: glyph.object?.integer(WIDTH) ?? width,
                  rows: glyph.object?.texts(ROWS) ?? [])
      }

      return rows.enumerated().sorted {
         ($0.element.code ?? Int.max, $0.offset) < ($1.element.code ?? Int.max, $1.offset)
      }.map(\.element)
   }

   /// The characters of the page the font has no glyph for. A text that uses one is refused.
   static func missing_characters(_ font: Document, _ page: CodePage) -> [String]
   {
      return page.glyph_codes.compactMap { page.characters[$0] }.filter { !glyphs(font).has($0) }
   }

   private static func glyph(_ font: Document, _ key: String) throws -> JsonObject
   {
      guard let glyph = glyphs(font).child(key) else
      {
         throw DocumentError("the font has no glyph \(JsonText.repr(key))")
      }

      return glyph
   }

   private static func check_metric(_ value: Int, _ what: String) throws
   {
      guard (0...FontCompiler.MAX_METRIC).contains(value) else
      {
         throw DocumentError("\(what) is 0-\(FontCompiler.MAX_METRIC)")
      }
   }

   /// Sets how far a glyph moves the pen.
   static func set_width(_ font: Document, _ key: String, _ width: Int) throws
   {
      try check_metric(width, "a width")
      try glyph(font, key)[WIDTH] = .int(width)
   }

   /// Sets one pixel of a glyph.
   static func set_pixel(_ font: Document, _ key: String, _ x: Int, _ y: Int, _ value: Int) throws
   {
      let (w, h) = cell(font)
      let digits = Array(FontCompiler.PIXEL_DIGITS)

      guard (0..<w).contains(x), (0..<h).contains(y) else
      {
         throw DocumentError("(\(x), \(y)) is off the \(w)x\(h) cell")
      }

      guard digits.indices.contains(value) else
      {
         throw DocumentError("a pixel is one of \(digits.map(String.init).joined(separator: ", "))")
      }

      let glyph = try glyph(font, key)
      var rows = glyph.texts(ROWS)

      guard rows.indices.contains(y), rows[y].count > x else
      {
         throw DocumentError("a glyph is \(h) rows of \(w) pixel digits")
      }

      var row = Array(rows[y])
      row[x] = digits[value]
      rows[y] = String(row)
      glyph[ROWS] = .strings(rows)
   }

   /// Replaces a glyph's rows.
   static func set_rows(_ font: Document, _ key: String, _ rows: [String]) throws
   {
      let (w, h) = cell(font)

      guard rows.count == h, rows.allSatisfy({ $0.count == w &&
                                              $0.allSatisfy(FontCompiler.PIXEL_DIGITS.contains) }) else
      {
         throw DocumentError("a glyph is \(h) rows of \(w) pixel digits")
      }

      try glyph(font, key)[ROWS] = .strings(rows)
   }

   /// Adds a blank glyph.
   static func add_glyph(_ font: Document, _ key: String, width: Int? = nil) throws
   {
      let glyphs = font.data.child_or_new(GLYPHS)

      guard !key.isEmpty else
      {
         throw DocumentError("a glyph is keyed by its character or #name")
      }

      guard !glyphs.has(key) else
      {
         throw DocumentError("the font has a glyph \(JsonText.repr(key)) already")
      }

      let (w, h) = cell(font)
      try check_metric(width ?? w, "a width")
      let blank = Json.string(String(repeating: BLANK, count: w))
      glyphs[key] = .object(JsonObject([(WIDTH, .int(width ?? w)),
                                        (ROWS, .array(JsonArray(Array(repeating: blank, count: h))))]))
   }

   /// Removes a glyph.
   static func remove_glyph(_ font: Document, _ key: String) throws
   {
      _ = try glyph(font, key)
      glyphs(font).remove(key)
   }

   /// The rows of a glyph a window draws, as the font says it; 0: the whole cell.
   static func glyph_height(_ font: Document) -> Int { font.data.integer(Metric.glyph_height.rawValue) ?? 0 }

   /// The rows of a glyph a window draws.
   static func drawn_rows(_ font: Document) -> Int
   {
      let (height, stated) = (cell(font).h, glyph_height(font))
      return stated > 0 && stated < height ? stated : height
   }

   /// Sets the line height, the letter spacing or the rows a window draws.
   static func set_metric(_ font: Document, _ metric: Metric, _ value: Int) throws
   {
      guard metric == .glyph_height else
      {
         try check_metric(value, metric.rawValue)
         font.data[metric.rawValue] = .int(value)
         return
      }

      let height = cell(font).h

      guard (0...max(0, height)).contains(value) else
      {
         throw DocumentError("glyph_height is 0-\(height) (0: the whole cell)")
      }

      if value == 0
      {
         font.data.remove(metric.rawValue)
      }
      else
      {
         font.data[metric.rawValue] = .int(value)
      }
   }

   /// Changes the cell; glyphs are cut or get transparent pixels at the right and the bottom.
   static func set_cell(_ font: Document, _ w: Int, _ h: Int) throws
   {
      let most = FontCompiler.MAX_CELL

      guard (1...most).contains(w), (1...most).contains(h), w % FontCompiler.WIDTH_STEP == 0 else
      {
         throw DocumentError("a cell is 1-\(most) pixels each way, its width a multiple of \(FontCompiler.WIDTH_STEP)")
      }

      let blank = String(repeating: BLANK, count: w)

      for glyph in glyphs(font).entries.compactMap(\.1.object)
      {
         let rows = glyph.texts(ROWS).prefix(h).map { String(($0 + blank).prefix(w)) }
         glyph[ROWS] = .strings(rows + Array(repeating: blank, count: h - rows.count))
      }

      font.data[CELL] = .integers([w, h])

      if glyph_height(font) > h
      {
         font.data[Metric.glyph_height.rawValue] = .int(h)
      }
   }
}
