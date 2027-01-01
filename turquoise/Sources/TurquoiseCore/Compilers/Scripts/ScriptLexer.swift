/// A script source or its manifest is wrong, at a place.
public struct ScriptError: MessageError, Equatable
{
   /// What is wrong, without the place.
   public let reason: String

   /// The source, or nothing for the manifest.
   public let file: String

   /// The line and column, from 1; 0 when there is none.
   public let line: Int
   public let column: Int

   public init(_ reason: String, file: String = "", line: Int = 0, column: Int = 0)
   {
      self.reason = reason
      self.file = file
      self.line = line
      self.column = column
   }

   public var message: String { "\(ScriptError.place(file, line, column)): \(reason)" }

   /// A place as messages show it.
   static func place(_ file: String, _ line: Int, _ column: Int) -> String
   {
      return (file.isEmpty ? "manifest" : file) + (line == 0 ? "" : ":\(line):\(column)")
   }
}

/// A word, number, text or symbol of a script source.
public struct ScriptToken: Equatable
{
   public enum Kind: String
   {
      case text = "string", reference = "ref", number, name, symbol = "sym", end = "eof"
   }

   public let kind: Kind

   /// The source's characters; a text's without its quotes and escapes.
   public let text: String

   /// Where it starts, from 1.
   public let line: Int
   public let column: Int
}

/// Splits script sources into tokens.
public struct ScriptLexer
{
   private static let LONG_SYMBOLS: Set = ["->", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "&&",
                                           "||", ".."]
   private static let SYMBOLS = Set("{}()[];,:=<>!".unicodeScalars)
   private static let LONG_SYMBOL = 2
   private static let HEX_PREFIX = 2
   private static let HEX = 16
   private static let DECIMAL = 10

   private let characters: [UnicodeScalar]
   private let file: String
   private let keywords: Set<String>
   private var at = 0
   private var line = 1
   private var line_start = 0

   /// A source's tokens, the end last.
   public static func tokens(_ source: String, file: String, keywords: Set<String>) throws -> [ScriptToken]
   {
      var lexer = ScriptLexer(characters: Array(source.unicodeScalars), file: file, keywords: keywords)
      return try lexer.run()
   }

   /// A number token's value. One no number type holds becomes the largest, which every check refuses.
   static func value(of token: String) -> Int
   {
      let is_negative = token.hasPrefix("-")
      let digits = is_negative ? token.dropFirst() : token[...]
      let is_hex = digits.lowercased().hasPrefix("0x")
      let value = Int(is_hex ? digits.dropFirst(HEX_PREFIX) : digits, radix: is_hex ? HEX : DECIMAL) ?? Int.max
      return is_negative ? -value : value
   }

   private init(characters: [UnicodeScalar], file: String, keywords: Set<String>)
   {
      self.characters = characters
      self.file = file
      self.keywords = keywords
   }

   // -- characters ---------------------------------------------------------------------------------------------------

   private static func starts_name(_ character: UnicodeScalar?) -> Bool
   {
      return character.map { $0 == "_" || $0.isASCII && $0.properties.isAlphabetic } ?? false
   }

   private static func is_digit(_ character: UnicodeScalar?) -> Bool
   {
      return character.map { ("0"..."9").contains($0) } ?? false
   }

   private static func continues_name(_ character: UnicodeScalar?) -> Bool
   {
      return starts_name(character) || is_digit(character)
   }

   private static func continues_reference(_ character: UnicodeScalar?) -> Bool
   {
      return continues_name(character) || character == "." || character == "'" || character == "-"
   }

   private func character(_ index: Int) -> UnicodeScalar? { index < characters.count ? characters[index] : nil }

   private func text(_ from: Int, _ to: Int) -> String
   {
      return String(String.UnicodeScalarView(characters[from..<to]))
   }

   /// The first index from one on whose character does not fit.
   private func end(from index: Int, while fits: (UnicodeScalar?) -> Bool) -> Int
   {
      var end = index

      while fits(character(end))
      {
         end += 1
      }

      return end
   }

   // -- tokens -------------------------------------------------------------------------------------------------------

   private mutating func run() throws -> [ScriptToken]
   {
      var tokens: [ScriptToken] = []

      while let next = character(at)
      {
         let (kind, value, end) = try token(next)

         if let kind
         {
            tokens.append(ScriptToken(kind: kind, text: value, line: line, column: at - line_start + 1))
         }

         for index in at..<end where characters[index] == "\n"
         {
            line += 1
            line_start = index + 1
         }

         at = end
      }

      return tokens + [ScriptToken(kind: .end, text: "", line: line, column: at - line_start + 1)]
   }

   /// What starts here: its kind (nil for spaces and comments), its text and its end.
   private func token(_ next: UnicodeScalar) throws -> (ScriptToken.Kind?, String, Int)
   {
      if let end = blank(next)
      {
         return (nil, "", end)
      }

      if next == "\"", let end = quote_end(at)
      {
         return (.text, try unescaped(at + 1, end - 1), end)
      }

      if ScriptLexer.starts_name(next)
      {
         let end = end(from: at, while: ScriptLexer.continues_name)
         let name = text(at, end)

         if !keywords.contains(name), character(end) == ":", let rest_end = reference_end(end + 1)
         {
            let is_quoted = character(end + 1) == "\""
            let rest = is_quoted ? try unescaped(end + 2, rest_end - 1) : text(end + 1, rest_end)
            return (.reference, "\(name):\(rest)", rest_end)
         }

         return (.name, name, end)
      }

      if let end = number_end()
      {
         return (.number, text(at, end), end)
      }

      let long = text(at, min(at + ScriptLexer.LONG_SYMBOL, characters.count))

      if ScriptLexer.LONG_SYMBOLS.contains(long)
      {
         return (.symbol, long, at + ScriptLexer.LONG_SYMBOL)
      }

      guard ScriptLexer.SYMBOLS.contains(next) else
      {
         throw error("unexpected character \(JsonText.repr(.string(String(next))))")
      }

      return (.symbol, String(next), at + 1)
   }

   private func error(_ reason: String) -> ScriptError
   {
      return ScriptError(reason, file: file, line: line, column: at - line_start + 1)
   }

   /// The end of the spaces or the comment that starts here, or nil.
   private func blank(_ next: UnicodeScalar) -> Int?
   {
      let is_space = { (character: UnicodeScalar?) in [" ", "\t", "\r", "\n"].contains(character) }

      if is_space(next)
      {
         return end(from: at, while: is_space)
      }

      guard next == "/" else
      {
         return nil
      }

      switch character(at + 1)
      {
         case "/":
            return end(from: at) { $0 != nil && $0 != "\n" }

         case "*":
            let first = at + 2
            let close = (first..<max(first, characters.count)).first { characters[$0] == "*" && character($0 + 1) == "/" }
            return close.map { $0 + 2 }

         default:
            return nil
      }
   }

   /// The end of a quoted text that starts at an index, or nil when its line ends first.
   private func quote_end(_ start: Int) -> Int?
   {
      var index = start + 1

      while let next = character(index), next != "\n"
      {
         if next == "\""
         {
            return index + 1
         }

         // A backslash takes any character with it, also a line's end.
         index += next == "\\" ? 2 : 1
      }

      return nil
   }

   /// The end of a reference's name, or nil when none starts at an index.
   private func reference_end(_ start: Int) -> Int?
   {
      if character(start) == "\""
      {
         return quote_end(start)
      }

      guard ScriptLexer.continues_name(character(start)) else
      {
         return nil
      }

      let end = end(from: start, while: ScriptLexer.continues_reference)
      return keywords.contains(text(start, end)) ? nil : end
   }

   private func number_end() -> Int?
   {
      let first = character(at) == "-" ? at + 1 : at

      guard ScriptLexer.is_digit(character(first)) else
      {
         return nil
      }

      if character(first) == "0", character(first + 1) == "x" || character(first + 1) == "X"
      {
         let digits = first + ScriptLexer.HEX_PREFIX
         let end = end(from: digits) { $0.map { $0.isASCII && $0.properties.isASCIIHexDigit } ?? false }

         if end > digits
         {
            return end
         }
      }

      return end(from: first, while: ScriptLexer.is_digit)
   }

   /// The characters of a quoted text, with its escapes replaced.
   private func unescaped(_ from: Int, _ to: Int) throws -> String
   {
      var output = String.UnicodeScalarView()
      var index = from

      while index < to
      {
         if characters[index] == "\\"
         {
            index += 1

            switch characters[index]
            {
               case "n":
                  output.append("\n")

               case "\"", "\\":
                  output.append(characters[index])

               default:
                  throw error("unknown escape \\\(characters[index]) in a string")
            }
         }
         else
         {
            output.append(characters[index])
         }

         index += 1
      }

      return String(output)
   }
}
