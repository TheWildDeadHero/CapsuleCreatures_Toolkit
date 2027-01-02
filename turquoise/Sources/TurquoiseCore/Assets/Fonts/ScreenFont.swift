import Foundation

/// A font of glyphs in 8 by 8 cells, which texts printed straight on the screen use. Its file has a line per character:
/// the character's code points, then its rows of points and "#".
struct ScreenFont
{
   /// Pixels across and down a cell.
   static let CELL = 8

   /// Values of a cell's pixels.
   static let EMPTY: UInt8 = 0
   static let INK: UInt8 = 1
   static let SHADOW: UInt8 = 2

   static let DEFAULT_FILE = "assets/fonts/default_8x8.txt"
   private static let GLYPH_WIDTH = 5
   private static let LEFT_COLUMN = 1
   private static let ROWS = 7...8
   private static let INK_MARK: Character = "#"
   private static let EMPTY_MARK: Character = "."
   private static let PREFIXES = ["0x", "U+"]
   private static let SEPARATOR: Character = "+"
   private static let HEX_RADIX = 16
   private static let LABELLED: ClosedRange<UInt32> = 0x20...0x7E

   /// The cells by code, each 64 pixels, rows first.
   private(set) var cells: [Int: [UInt8]] = [:]

   /// Reads fonts for a code page. Characters without a glyph are left out; a character of several files keeps its
   /// first.
   init(_ files: [String], _ page: CodePage) throws
   {
      var rows: [String: [String]] = [:]

      for file in files
      {
         rows.merge(try ScreenFont.read(file), uniquingKeysWith: { first, _ in first })
      }

      cells = page.characters.compactMapValues { rows[$0].map(ScreenFont.cell) }
   }

   /// A glyph's cell: its shadow falls one pixel down and right on what is empty.
   private static func cell(_ rows: [String]) -> [UInt8]
   {
      var cell = Array(repeating: EMPTY, count: CELL * CELL)

      for (y, row) in rows.enumerated()
      {
         for (x, mark) in row.enumerated() where mark == INK_MARK
         {
            cell[y * CELL + x + LEFT_COLUMN] = INK
         }
      }

      for y in 0..<CELL - 1
      {
         for x in 0..<CELL - 1 where cell[y * CELL + x] == INK && cell[(y + 1) * CELL + x + 1] == EMPTY
         {
            cell[(y + 1) * CELL + x + 1] = SHADOW
         }
      }

      return cell
   }

   /// The character a line's first word names, or nil.
   private static func character(_ word: String) -> String?
   {
      var text = String.UnicodeScalarView()
      var rest = Substring(word)

      while !rest.isEmpty
      {
         guard let prefix = PREFIXES.first(where: { rest.uppercased().hasPrefix($0.uppercased()) }) else
         {
            return nil
         }

         rest = rest.dropFirst(prefix.count)
         let digits = rest.prefix { $0 != SEPARATOR }
         rest = rest.dropFirst(digits.count + 1)

         guard let scalar = UInt32(digits, radix: HEX_RADIX).flatMap(Unicode.Scalar.init) else
         {
            return nil
         }

         text.append(scalar)
      }

      return text.isEmpty ? nil : String(text)
   }

   /// How messages name a character.
   private static func label(_ character: String) -> String
   {
      let scalars = character.unicodeScalars

      if character == "\\"
      {
         return "backslash"
      }

      if scalars.count == 1, let only = scalars.first, LABELLED.contains(only.value)
      {
         return character
      }

      return scalars.map { "U+" + String(format: "%04X", $0.value) }.joined(separator: " ")
   }

   private static func read(_ file: String) throws -> [String: [String]]
   {
      var glyphs: [String: [String]] = [:]

      for (index, line) in String(decoding: try Files.read(file),
                                  as: UTF8.self).components(separatedBy: "\n").enumerated()
      {
         let parts = line.split(whereSeparator: \.isWhitespace).map(String.init)

         guard let first = parts.first, !first.hasPrefix(String(INK_MARK)) else
         {
            continue
         }

         let refusal = { (message: String) in ManifestError("\(file):\(index + 1): error: \(message)") }

         guard let character = character(first) else
         {
            throw refusal("expected a code point (0x41 or U+0041), got \(JsonText.repr(first))")
         }

         let (rows, name) = (Array(parts.dropFirst()), label(character))

         guard glyphs[character] == nil else
         {
            throw refusal("character \(name) is defined twice")
         }

         guard ROWS.contains(rows.count) else
         {
            throw refusal("glyph \(name) has \(rows.count) rows, expected \(ROWS.lowerBound)-\(ROWS.upperBound)")
         }

         if let bad = rows.first(where: { $0.count != GLYPH_WIDTH || !$0.allSatisfy([INK_MARK, EMPTY_MARK].contains) })
         {
            throw refusal("glyph \(name): row \(JsonText.repr(bad)) must be \(GLYPH_WIDTH) of '.' or '#'")
         }

         glyphs[character] = rows
      }

      return glyphs
   }

   /// What the build refuses in the fonts of a page, or nil: a character in two files, or one without a glyph.
   static func problem(_ files: [String], _ page: CodePage) -> String?
   {
      do
      {
         var glyphs: [String: [String]] = [:]

         for file in files
         {
            let more = try read(file)
            let twice = more.keys.filter { glyphs[$0] != nil }.sorted()

            guard twice.isEmpty else
            {
               throw ManifestError("\(Files.name(of: file)) defines characters the font already has: " +
                                   twice.map(label).joined(separator: ", "))
            }

            glyphs.merge(more, uniquingKeysWith: { first, _ in first })
         }

         let missing = page.characters.sorted { $0.key < $1.key }.filter { glyphs[$0.value] == nil }

         guard missing.isEmpty else
         {
            let listed = missing.map { "0x" + String(format: "%02X", $0.key) + " (\(label($0.value)))" }
            throw ManifestError("missing glyphs for code page \(JsonText.repr(page.id)): " +
                                listed.joined(separator: ", "))
         }

         return nil
      }
      catch
      {
         return words(for: error)
      }
   }
}
