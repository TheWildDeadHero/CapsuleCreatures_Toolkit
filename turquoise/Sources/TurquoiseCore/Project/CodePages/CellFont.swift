import Foundation

/// The engine's plain fonts, a text file with a glyph per line: five pixels across, in cells of 8 x 8 pixels with a
/// shadow (tools/font_compiler.py).
struct CellFont
{
   /// Pixels across and down a cell, and what they hold.
   static let CELL = 8
   static let INK: UInt8 = 1
   static let SHADOW: UInt8 = 2

   private static let GLYPH_WIDTH = 5
   private static let FIRST_COLUMN = 1
   private static let ROWS = 7...8
   private static let SET: Character = "#"
   private static let CLEAR: Character = "."
   private static let COMMENT = "#"
   private static let PREFIXES = ["0X", "U+"]
   private static let HEX = 16
   private static let PLAIN: ClosedRange<UInt32> = 0x20...0x7E

   /// Each character's rows.
   private(set) var glyphs: OrderedMap<String, [String]>

   init(_ path: String) throws
   {
      glyphs = OrderedMap([])

      for (index, line) in try Files.text(path).python_lines.enumerated()
      {
         let words = line.split(whereSeparator: \.isWhitespace).map(String.init)

         guard let first = words.first, !first.hasPrefix(CellFont.COMMENT) else
         {
            continue
         }

         func refusal(_ message: String) -> DocumentError { DocumentError("\(path):\(index + 1): error: \(message)") }

         guard let character = CellFont.character(first) else
         {
            throw refusal("expected a code point (0x41 or U+0041), got \(JsonText.repr(first))")
         }

         let label = CellFont.label(character)
         let rows = Array(words.dropFirst())

         guard glyphs[character] == nil else
         {
            throw refusal("character \(label) is defined twice")
         }

         guard CellFont.ROWS.contains(rows.count) else
         {
            throw refusal("glyph \(label) has \(rows.count) rows, expected 7-8")
         }

         if let row = rows.first(where: { row in
            row.count != CellFont.GLYPH_WIDTH || !row.allSatisfy { $0 == CellFont.SET || $0 == CellFont.CLEAR }
         })
         {
            throw refusal("glyph \(label): row \(JsonText.repr(row)) must be 5 of '.' or '#'")
         }

         glyphs[character] = rows
      }
   }

   /// The character a glyph's line starts with, given by its code points.
   private static func character(_ token: String) -> String?
   {
      var found = String.UnicodeScalarView()
      var rest = Substring(token)

      while !rest.isEmpty
      {
         guard let prefix = PREFIXES.first(where: { rest.uppercased().hasPrefix($0) }) else
         {
            return nil
         }

         rest = rest.dropFirst(prefix.count)
         let digits = rest.prefix { $0 != "+" }
         rest = rest.dropFirst(digits.count + 1)

         guard let scalar = UInt32(digits, radix: HEX).flatMap(Unicode.Scalar.init) else
         {
            return nil
         }

         found.append(scalar)
      }

      return found.isEmpty ? nil : String(found)
   }

   /// How messages name a character.
   private static func label(_ character: String) -> String
   {
      let scalars = Array(character.unicodeScalars)

      if character == "\\"
      {
         return "backslash"
      }

      return scalars.count == 1 && PLAIN.contains(scalars[0].value)
         ? character : scalars.map { String(format: "U+%04X", $0.value) }.joined(separator: " ")
   }

   /// Adds another file's glyphs. The build refuses a character both have.
   /// - Parameter keeps_first: whether the first glyph of such a character is kept instead, to show what there is.
   mutating func add(_ more: CellFont, _ name: String, keeps_first: Bool = false) throws
   {
      let twice = more.glyphs.keys.filter { glyphs[$0] != nil }

      guard twice.isEmpty || keeps_first else
      {
         throw DocumentError("\(name) defines characters the font already has: " +
                             twice.map(CellFont.label).joined(separator: ", "))
      }

      for (character, rows) in more.glyphs.entries where glyphs[character] == nil
      {
         glyphs[character] = rows
      }
   }

   /// Refuses a page with a character the font has no glyph for.
   func check(_ page: CodePage) throws
   {
      let missing = page.glyph_codes.compactMap { code in
         page.characters[code].flatMap { character in
            glyphs[character] == nil ? String(format: "0x%02X", code) + " (\(CellFont.label(character)))" : nil
         }
      }

      guard missing.isEmpty else
      {
         throw DocumentError("missing glyphs for code page \(JsonText.repr(page.id)): " +
                             missing.joined(separator: ", "))
      }
   }

   /// A character's cell, row by row, or nil without a glyph.
   func cell(_ character: String) -> [UInt8]?
   {
      guard let rows = glyphs[character] else
      {
         return nil
      }

      let size = CellFont.CELL
      var cell = [UInt8](repeating: 0, count: size * size)

      for (y, row) in rows.enumerated()
      {
         for (x, mark) in row.enumerated() where mark == CellFont.SET
         {
            cell[y * size + x + CellFont.FIRST_COLUMN] = CellFont.INK
         }
      }

      // A set pixel casts a shadow one pixel down and right, onto empty ones.
      for y in 0..<size - 1
      {
         for x in 0..<size - 1
            where cell[y * size + x] == CellFont.INK && cell[(y + 1) * size + x + 1] == 0
         {
            cell[(y + 1) * size + x + 1] = CellFont.SHADOW
         }
      }

      return cell
   }
}
