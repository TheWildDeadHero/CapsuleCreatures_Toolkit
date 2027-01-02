import Foundation

/// JSON as Python's json module writes it. A file a tool wrote this way keeps its layout, so an edit changes only the
/// lines it touches; every other manifest has the compact layout of `JsonText`.
public enum PlainJson
{
   /// A layout of Python's json module.
   public struct Layout: Equatable
   {
      /// Spaces per level, or nil for everything on one line.
      public let indent: Int?

      /// Whether characters beyond ASCII are written as escapes.
      public let ascii_only: Bool

      /// The layout the editors write scripts manifests in.
      public static let SCRIPTS = Layout(indent: 2, ascii_only: true)

      private static let TRIED_INDENTS: [Int?] = [1, 2, 3, 4, nil]

      public init(indent: Int?, ascii_only: Bool)
      {
         self.indent = indent
         self.ascii_only = ascii_only
      }

      /// The layout a file's text was written in, or nil when it is none of Python's own.
      /// - Parameters:
      ///   - text: The file's text.
      ///   - value: What it holds.
      static func detect(_ text: String, _ value: Json) -> Layout?
      {
         let unix = text.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\r", with: "\n")
         let layouts = TRIED_INDENTS.flatMap { indent in
            [false, true].map { Layout(indent: indent, ascii_only: $0) }
         }
         return layouts.first { PlainJson.format(value, $0) + "\n" == unix }
      }
   }

   private static let HEX = 16
   private static let ESCAPE_DIGITS = 4
   private static let FIRST_PRINTABLE: Unicode.Scalar = " "
   private static let LAST_PRINTABLE: Unicode.Scalar = "~"
   private static let ESCAPES: [Unicode.Scalar: String] = ["\"": "\\\"", "\\": "\\\\", "\n": "\\n", "\r": "\\r",
                                                           "\t": "\\t", "\u{8}": "\\b", "\u{C}": "\\f"]

   /// Formats a value (no trailing newline).
   public static func format(_ value: Json, _ layout: Layout = .SCRIPTS) -> String { format(value, layout, level: 0) }

   private static func format(_ value: Json, _ layout: Layout, level: Int) -> String
   {
      switch value
      {
         case .null:
            return "null"

         case .bool(let flag):
            return flag ? "true" : "false"

         case .string(let text):
            return quoted(text, layout)

         case .array(let list):
            return block("[", list.items.map { format($0, layout, level: level + 1) }, "]", layout, level)

         case .object(let object):
            let items = object.entries.map { "\(quoted($0, layout)): \(format($1, layout, level: level + 1))" }
            return block("{", items, "}", layout, level)

         default:
            return JsonText.number_text(value)
      }
   }

   private static func block(_ start: String, _ items: [String], _ end: String, _ layout: Layout,
                             _ level: Int) -> String
   {
      guard !items.isEmpty else
      {
         return start + end
      }

      guard let indent = layout.indent else
      {
         return start + items.joined(separator: ", ") + end
      }

      let outer = "\n" + String(repeating: " ", count: indent * level)
      let inner = outer + String(repeating: " ", count: indent)
      return start + inner + items.joined(separator: "," + inner) + outer + end
   }

   private static func quoted(_ text: String, _ layout: Layout) -> String
   {
      var made = "\""

      for scalar in text.unicodeScalars
      {
         if let escape = ESCAPES[scalar]
         {
            made += escape
         }
         else if scalar >= FIRST_PRINTABLE && (scalar <= LAST_PRINTABLE || !layout.ascii_only)
         {
            made.unicodeScalars.append(scalar)
         }
         else
         {
            for unit in String(scalar).utf16
            {
               let digits = String(unit, radix: HEX)
               made += "\\u" + String(repeating: "0", count: ESCAPE_DIGITS - digits.count) + digits
            }
         }
      }

      return made + "\""
   }
}
