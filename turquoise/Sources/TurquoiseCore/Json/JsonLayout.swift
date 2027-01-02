/// The layout of a JSON file: the editors' compact one, or one of Python's own with an entry per line. A file written
/// by another tool keeps its layout, so an edit changes only the lines it touches.
public enum JsonLayout: Equatable
{
   /// The layout of `JsonText`.
   case compact

   /// Python's json.dumps: an entry per line with an indent, or all on one line without; optionally only ASCII.
   case python(indent: Int?, is_ascii: Bool)

   /// The indents a file is tried with.
   private static let INDENTS: [Int?] = [1, 2, 3, 4, nil]
   private static let HEX = 16
   private static let ESCAPE_DIGITS = 4
   private static let LAST_ASCII: Unicode.Scalar = "\u{7F}"

   /// The layout a file's text was written in, given its value.
   public static func of(_ text: String, _ value: Json) -> JsonLayout
   {
      for indent in INDENTS
      {
         for is_ascii in [false, true] where JsonLayout.python(indent: indent, is_ascii: is_ascii).file(value) == text
         {
            return .python(indent: indent, is_ascii: is_ascii)
         }
      }

      return .compact
   }

   /// A value as the whole text of a file, with its last line end.
   public func file(_ value: Json) -> String { text(value) + "\n" }

   /// A value as text.
   public func text(_ value: Json) -> String
   {
      switch self
      {
         case .compact:
            return JsonText.format(value)

         case .python(let indent, let is_ascii):
            let made = indent.map { JsonLayout.lines(value, String(repeating: " ", count: $0), "\n") } ??
                       JsonText.format_flat(value)
            return is_ascii ? JsonLayout.ascii(made) : made
      }
   }

   private static func lines(_ value: Json, _ step: String, _ line: String) -> String
   {
      let inner = line + step

      switch value
      {
         case .array(let list) where list.count > 0:
            return "[" + inner + list.items.map { lines($0, step, inner) }.joined(separator: "," + inner) + line + "]"

         case .object(let object) where object.count > 0:
            let entries = object.entries.map { "\(JsonText.format_flat(.string($0))): \(lines($1, step, inner))" }
            return "{" + inner + entries.joined(separator: "," + inner) + line + "}"

         default:
            return JsonText.format_flat(value)
      }
   }

   /// Escapes what is not ASCII. Such characters stand only inside quoted texts, so the whole text can be read at once.
   private static func ascii(_ text: String) -> String
   {
      var made = ""

      for scalar in text.unicodeScalars
      {
         guard scalar > LAST_ASCII else
         {
            made.unicodeScalars.append(scalar)
            continue
         }

         for unit in String(scalar).utf16
         {
            let digits = String(unit, radix: HEX)
            made += "\\u" + String(repeating: "0", count: ESCAPE_DIGITS - digits.count) + digits
         }
      }

      return made
   }
}
