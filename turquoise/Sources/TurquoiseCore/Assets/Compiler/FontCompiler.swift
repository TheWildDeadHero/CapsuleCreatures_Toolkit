/// A font whose glyphs have widths of their own, as the engine's compiler makes it.
struct CompiledFont
{
   /// A glyph's pixels, rows first (0 transparent, 1 ink, 2 shadow, 3 fill), and how far the pen moves for it.
   struct Glyph
   {
      let pixels: [UInt8]
      let width: Int
   }

   /// Pixels across and down a glyph's cell.
   let w: Int
   let h: Int

   /// Pixels from a line to the next.
   let line_height: Int

   /// Pixels between two glyphs.
   let letter_spacing: Int

   /// Rows of a glyph a window draws; 0 for the whole cell.
   let glyph_height: Int

   /// The glyphs by code.
   let glyphs: [Int: Glyph]

   /// The codes from the first glyph's to the last one's.
   var codes: ClosedRange<Int> { (glyphs.keys.min() ?? 0)...(glyphs.keys.max() ?? 0) }

   /// How far the pen moves for a code, without the letter spacing; 0 for one without a glyph.
   func width(_ code: Int) -> Int { glyphs[code]?.width ?? 0 }
}

/// Compiles fonts whose glyphs have widths of their own ("capsule.font/2").
enum FontCompiler
{
   /// The schema of such a font.
   static let SCHEMA = "capsule.font/2"

   /// Most pixels across or down a cell.
   static let MAX_CELL = 32

   /// Largest width, line height or letter spacing.
   static let MAX_METRIC = 255

   /// A cell's width is a multiple of the pixels in a packed byte.
   static let WIDTH_STEP = 4
   static let PIXEL_DIGITS = "0123"
   static let GLYPH_MARK: Character = "#"

   private static let KEYS: Set = ["schema", "name", "cell", "line_height", "letter_spacing", "glyph_height", "glyphs",
                                   "editor"]
   private static let PAIR = 2

   /// Compiles a font file.
   static func load(_ path: String, _ page: CodePage) throws -> CompiledFont
   {
      let where_ = Files.name(of: path)
      let data: Json

      do
      {
         data = try JsonText.parse(String(decoding: Files.read(path), as: UTF8.self))
      }
      catch
      {
         throw ManifestError("\(where_): cannot read the font (\(words(for: error)))")
      }

      return try compile(data, page, where_)
   }

   /// Compiles a font for a code page, which says the code of each glyph.
   /// - Parameter where_: the font's file name, for messages.
   static func compile(_ value: Json, _ page: CodePage, _ where_: String) throws -> CompiledFont
   {
      guard let data = value.object, data.text("schema") == SCHEMA else
      {
         throw ManifestError("\(where_): schema must be '\(SCHEMA)'")
      }

      let unknown = data.keys.filter { !KEYS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): unknown keys \(JsonText.repr(.strings(unknown)))")
      }

      let cell = data.array("cell")?.items.compactMap { AssetValues.loose($0, 1...MAX_CELL) } ?? []

      guard data.array("cell")?.count == PAIR, cell.count == PAIR, cell[0] % WIDTH_STEP == 0 else
      {
         throw ManifestError("\(where_): cell is [width, height], 1-\(MAX_CELL) pixels, the width a multiple of " +
                             "\(WIDTH_STEP)")
      }

      let (w, h) = (cell[0], cell[1])
      let line_height = try metric(data, "line_height", missing: h, where_)
      let letter_spacing = try metric(data, "letter_spacing", missing: 0, where_)

      guard let glyph_height = AssetValues.strict(data.get("glyph_height", missing: 0), 0...h) else
      {
         throw ManifestError("\(where_): glyph_height is 0-\(h) (0: the whole cell)")
      }

      guard let given = data.child("glyphs"), given.count > 0 else
      {
         throw ManifestError("\(where_): glyphs is an object of character -> glyph")
      }

      var glyphs: [Int: CompiledFont.Glyph] = [:]

      for (key, glyph) in given.entries
      {
         let at = "\(where_): glyph \(JsonText.repr(.string(key)))"

         guard let code = code(of: key, page) else
         {
            throw ManifestError("\(at): not a character (or one-code named glyph) of the code page " +
                                JsonText.repr(.string(page.id)))
         }

         glyphs[code] = try read_glyph(glyph, w, h, at)
      }

      return CompiledFont(w: w, h: h, line_height: line_height, letter_spacing: letter_spacing,
                          glyph_height: glyph_height, glyphs: glyphs)
   }

   /// The code of a font's glyph key (a character, or "#" and a named glyph), or nil when the page has none.
   static func code(of key: String, _ page: CodePage) -> Int?
   {
      let named = key.first == GLYPH_MARK ? page.named_glyphs[String(key.dropFirst())] : nil
      let codes = named ?? page.codes(of: key)
      return codes?.count == 1 ? codes?.first : nil
   }

   private static func metric(_ data: JsonObject, _ key: String, missing: Int, _ where_: String) throws -> Int
   {
      guard let value = AssetValues.loose(data.get(key, missing: .int(missing)), 0...MAX_METRIC) else
      {
         throw ManifestError("\(where_): \(key) is 0-\(MAX_METRIC)")
      }

      return value
   }

   private static func read_glyph(_ value: Json, _ w: Int, _ h: Int, _ where_: String) throws -> CompiledFont.Glyph
   {
      guard let glyph = value.object, let rows = glyph.array("rows")?.items, rows.count == h else
      {
         throw ManifestError("\(where_): rows are \(h) strings of \(w) pixel digits")
      }

      guard let width = AssetValues.loose(glyph.get("width", missing: .int(w)), 0...MAX_METRIC) else
      {
         throw ManifestError("\(where_): width is 0-\(MAX_METRIC)")
      }

      let pixels = try rows.flatMap { row -> [UInt8] in
         guard let text = row.text, text.unicodeScalars.count == w, text.allSatisfy(PIXEL_DIGITS.contains) else
         {
            throw ManifestError("\(where_): row \(JsonText.repr(row)) is \(w) of \(PIXEL_DIGITS)")
         }

         return text.utf8.map { $0 - UInt8(ascii: "0") }
      }

      return CompiledFont.Glyph(pixels: pixels, width: width)
   }
}
