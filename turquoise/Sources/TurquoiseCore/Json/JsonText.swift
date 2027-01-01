import Foundation

/// Reads and writes manifest files in the Python editor's layout: any object or array that fits on one line stays on
/// one line, the rest is indented. A file saved by either editor is byte for byte the same.
public enum JsonText
{
   /// Lines longer than this (in characters) are broken up.
   public static let LINE_WIDTH = 110

   /// Indent per level.
   public static let INDENT = "  "

   private static let HEX_RADIX = 16

   /// Digits of a \u escape, and of a \x escape in Python's notation.
   private static let UNICODE_DIGITS = 4
   private static let HEX_DIGITS = 2

   private static let FIRST_PRINTABLE: Unicode.Scalar = " "

   /// Decimal exponents outside this range are written in scientific form, as Python does.
   private static let PLAIN_EXPONENTS = -4..<16

   // -- files --------------------------------------------------------------------------------------------------------

   /// Parses JSON text.
   public static func parse(_ text: String) throws -> Json { try JsonReader.parse(text) }

   /// Reads a manifest file, which must hold an object.
   public static func load(_ path: String) throws -> JsonObject { try load_with_text(path).data }

   /// Reads a manifest file and gives its text too.
   static func load_with_text(_ path: String) throws -> (data: JsonObject, text: String)
   {
      let content = try Files.read(path)

      guard let text = String(validatingUTF8: content.map { CChar(bitPattern: $0) } + [0]),
            text.utf8.count == content.count else
      {
         throw JsonError("\(path): not UTF-8 text")
      }

      guard let found = try parse(text).object else
      {
         throw JsonError("\(path): expected an object")
      }

      return (found, text)
   }

   /// Writes a manifest file, in the compact layout when no other is given. Lines end with LF on every system, as the
   /// repositories store them.
   public static func save(_ path: String, _ value: Json, _ layout: PlainJson.Layout? = nil) throws
   {
      let text = layout.map { PlainJson.format(value, $0) } ?? format(value)
      try Files.write(path, Array((text + "\n").utf8))
   }

   // -- layout -------------------------------------------------------------------------------------------------------

   /// Formats a value in the compact layout (no trailing newline).
   public static func format(_ value: Json) -> String
   {
      var text = ""
      write_layout(&text, value, level: 0)
      return text
   }

   /// Formats a value on one line.
   public static func format_flat(_ value: Json) -> String
   {
      var text = ""
      write_flat(&text, value)
      return text
   }

   private static func write_layout(_ text: inout String, _ value: Json, level: Int)
   {
      let flat = format_flat(value)
      let fits = flat.unicodeScalars.count + INDENT.count * level <= LINE_WIDTH

      switch value
      {
         case .object(let found) where !fits:
            write_block(&text, "{", "}", Array(found.entries), level: level) { text, entry in
               write_string(&text, entry.0)
               text += ": "
               write_layout(&text, entry.1, level: level + 1)
            }

         case .array(let found) where !fits:
            write_block(&text, "[", "]", found.items, level: level) { text, entry in
               write_layout(&text, entry, level: level + 1)
            }

         default:
            text += flat
      }
   }

   /// Writes a container with an entry per line.
   private static func write_block<Entry>(_ text: inout String, _ open: String, _ close: String, _ entries: [Entry],
                                          level: Int, _ write: (inout String, Entry) -> Void)
   {
      let indent = String(repeating: INDENT, count: level)
      text += open + "\n"

      for (index, entry) in entries.enumerated()
      {
         text += index > 0 ? ",\n" : ""
         text += indent + INDENT
         write(&text, entry)
      }

      text += "\n" + indent + close
   }

   private static func write_flat(_ text: inout String, _ value: Json)
   {
      switch value
      {
         case .object(let found):
            text += "{"

            for (index, (key, entry)) in found.entries.enumerated()
            {
               text += index > 0 ? ", " : ""
               write_string(&text, key)
               text += ": "
               write_flat(&text, entry)
            }

            text += "}"

         case .array(let found):
            text += "["

            for (index, entry) in found.items.enumerated()
            {
               text += index > 0 ? ", " : ""
               write_flat(&text, entry)
            }

            text += "]"

         case .string(let words):
            write_string(&text, words)

         case .bool(let flag):
            text += flag ? "true" : "false"

         case .null:
            text += "null"

         default:
            text += number_text(value)
      }
   }

   private static func write_string(_ text: inout String, _ value: String)
   {
      text += "\""

      for scalar in value.unicodeScalars
      {
         switch scalar
         {
            case "\"":
               text += "\\\""

            case "\\":
               text += "\\\\"

            case "\n":
               text += "\\n"

            case "\r":
               text += "\\r"

            case "\t":
               text += "\\t"

            case "\u{C}":
               text += "\\f"

            case "\u{8}":
               text += "\\b"

            case ..<FIRST_PRINTABLE:
               text += "\\u" + hex(scalar, digits: UNICODE_DIGITS)

            default:
               text.unicodeScalars.append(scalar)
         }
      }

      text += "\""
   }

   private static func hex(_ scalar: Unicode.Scalar, digits: Int) -> String
   {
      let shown = String(scalar.value, radix: HEX_RADIX)
      return String(repeating: "0", count: max(0, digits - shown.count)) + shown
   }

   // -- numbers and quoting ------------------------------------------------------------------------------------------

   /// A number as Python writes it (the shortest text that reads back the same).
   public static func number_text(_ value: Json) -> String
   {
      switch value
      {
         case .int(let number):
            return String(number)

         case .big(let digits):
            return digits

         case .double(let number):
            return decimal_text(number)

         default:
            return ""
      }
   }

   private static func decimal_text(_ number: Double) -> String
   {
      let sign = number.sign == .minus ? "-" : ""

      guard number != 0 else
      {
         return sign + "0.0"
      }

      // Swift finds the shortest digits that read back the same; they are laid out again by Python's rules.
      let shortest = number.magnitude.description
      let parts = shortest.split(separator: "e")
      let scale = parts.count > 1 ? Int(parts[1])! : 0
      let mantissa = parts[0].split(separator: ".", omittingEmptySubsequences: false)
      let all_digits = mantissa.joined()
      let significant = all_digits.drop { $0 == "0" }

      // The decimal exponent of the first digit that is not zero.
      let exponent = scale + mantissa[0].count - 1 - (all_digits.count - significant.count)
      var digits = String(significant)

      while digits.count > 1 && digits.hasSuffix("0")
      {
         digits.removeLast()
      }

      if !PLAIN_EXPONENTS.contains(exponent)
      {
         let fraction = digits.count > 1 ? "." + digits.dropFirst() : ""
         let shown = String(exponent.magnitude)
         let padded = shown.count < HEX_DIGITS ? "0" + shown : shown
         return sign + digits.prefix(1) + fraction + "e" + (exponent < 0 ? "-" : "+") + padded
      }

      if exponent < 0
      {
         return sign + "0." + String(repeating: "0", count: -exponent - 1) + digits
      }

      let whole = digits + String(repeating: "0", count: max(0, exponent + 1 - digits.count))
      let rest = whole.dropFirst(exponent + 1)
      return sign + whole.prefix(exponent + 1) + "." + (rest.isEmpty ? "0" : rest)
   }

   /// A value as Python's repr() shows it. The compilers' messages quote values this way, so both editors report a
   /// broken manifest in the same words.
   public static func repr(_ value: Json) -> String
   {
      switch value
      {
         case .null:
            return "None"

         case .bool(let flag):
            return flag ? "True" : "False"

         case .string(let text):
            return repr(text)

         case .array(let found):
            return "[" + found.items.map(repr).joined(separator: ", ") + "]"

         case .object(let found):
            return "{" + found.entries.map { "\(repr($0)): \(repr($1))" }.joined(separator: ", ") + "}"

         default:
            return number_text(value)
      }
   }

   /// Text as Python's repr() shows it.
   public static func repr(_ text: String) -> String
   {
      let quote: Unicode.Scalar = text.contains("'") && !text.contains("\"") ? "\"" : "'"
      var shown = String(quote)

      for scalar in text.unicodeScalars
      {
         switch scalar
         {
            case "\\":
               shown += "\\\\"

            case "\n":
               shown += "\\n"

            case "\r":
               shown += "\\r"

            case "\t":
               shown += "\\t"

            case quote:
               shown += "\\" + String(quote)

            case ..<FIRST_PRINTABLE:
               shown += "\\x" + hex(scalar, digits: HEX_DIGITS)

            default:
               shown.unicodeScalars.append(scalar)
         }
      }

      return shown + String(quote)
   }
}
