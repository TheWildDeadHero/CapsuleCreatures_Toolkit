/// A word of effect code.
struct EffectToken
{
   enum Kind
   {
      case comment, text, decimal, number, name, symbol, end
   }

   let kind: Kind

   /// The source's characters; a text's or comment's without its marks.
   let text: String

   /// Where it starts, from 1.
   let line: Int
   let column: Int

   /// Whether a comment follows code on its line.
   var is_trailing = false

   /// Where it is among the source's characters.
   var start = 0
   var end = 0

   func is_symbol(_ wanted: String) -> Bool { kind == .symbol && text == wanted }

   func is_word(_ wanted: String) -> Bool { kind == .name && text == wanted }
}

/// Splits effect code into words.
struct EffectLexer
{
   private typealias Scalars = [Unicode.Scalar]

   private static let LONG_SYMBOLS: Set = ["<<", ">>", "==", "!=", "<=", ">=", "+=", "-="]
   private static let SYMBOLS = Set("{}()[];,.=<>+-*/%".unicodeScalars)
   private static let PAIR = 2
   private static let HEX_PREFIX = 2

   private let characters: [Unicode.Scalar]
   private let file: String
   private var at = 0
   private var line = 1
   private var line_start = 0

   /// The words of a source, the end last.
   static func tokens(_ source: String, _ file: String) throws -> [EffectToken]
   {
      var lexer = EffectLexer(characters: Array(source.unicodeScalars), file: file)
      return try lexer.run()
   }

   private init(characters: [Unicode.Scalar], file: String)
   {
      self.characters = characters
      self.file = file
   }

   private static func is_digit(_ scalar: Unicode.Scalar) -> Bool { ("0"..."9").contains(scalar) }

   private static func is_hex(_ scalar: Unicode.Scalar) -> Bool
   {
      return is_digit(scalar) || ("a"..."f").contains(scalar) || ("A"..."F").contains(scalar)
   }

   private static func is_letter(_ scalar: Unicode.Scalar) -> Bool
   {
      return ("a"..."z").contains(scalar) || ("A"..."Z").contains(scalar) || scalar == "_"
   }

   /// Whether a name can be written without quotes.
   static func is_plain_name(_ name: String) -> Bool
   {
      let scalars = name.unicodeScalars
      return scalars.first.map(is_letter) == true && scalars.allSatisfy { is_letter($0) || is_digit($0) }
   }

   private func text(_ from: Int, _ to: Int) -> String { String(String.UnicodeScalarView(characters[from..<to])) }

   private func end(from start: Int, while belongs: (Unicode.Scalar) -> Bool) -> Int
   {
      return characters[min(start, characters.count)...].firstIndex { !belongs($0) } ?? characters.count
   }

   private mutating func run() throws -> [EffectToken]
   {
      var found: [EffectToken] = []

      while at < characters.count
      {
         let start = at
         let first = characters[start]
         let column = start - line_start + 1

         switch first
         {
            case "\n":
               (line, line_start) = (line + 1, start + 1)
               at += 1

            case " ", "\t", "\r":
               at += 1

            case "#":
               at = end(from: start) { $0 != "\n" }
               let is_spaced = start + 1 < at && characters[start + 1] == " "
               let body = text(start + (is_spaced ? EffectLexer.PAIR : 1), at)
               let is_trailing = found.last { $0.kind != .comment }?.line == line
               found.append(EffectToken(kind: .comment, text: body.without_end_spaces, line: line, column: column,
                                        is_trailing: is_trailing, start: start, end: at))

            default:
               guard let (kind, value) = try word(column) else
               {
                  throw ScriptError("unexpected character \(JsonText.repr(String(first)))", file: file, line: line,
                                    column: column)
               }

               found.append(EffectToken(kind: kind, text: value, line: line, column: column, start: start, end: at))
         }
      }

      return found + [EffectToken(kind: .end, text: "", line: line, column: at - line_start + 1, start: at, end: at)]
   }

   /// The word that starts here, or nil for a character that starts none.
   private mutating func word(_ column: Int) throws -> (EffectToken.Kind, String)?
   {
      let start = at
      let first = characters[start]

      if first == "\""
      {
         return try quoted(column).map { (.text, $0) }
      }

      if EffectLexer.is_letter(first)
      {
         at = end(from: start) { EffectLexer.is_letter($0) || EffectLexer.is_digit($0) }
         return (.name, text(start, at))
      }

      if EffectLexer.is_digit(first)
      {
         return number()
      }

      let pair = text(start, min(start + EffectLexer.PAIR, characters.count))

      guard EffectLexer.LONG_SYMBOLS.contains(pair) || EffectLexer.SYMBOLS.contains(first) else
      {
         return nil
      }

      at += EffectLexer.LONG_SYMBOLS.contains(pair) ? EffectLexer.PAIR : 1
      return (.symbol, text(start, at))
   }

   private mutating func number() -> (EffectToken.Kind, String)
   {
      let start = at
      let whole = end(from: start, while: EffectLexer.is_digit)
      let fraction = end(from: whole + 1, while: EffectLexer.is_digit)

      if whole < characters.count, characters[whole] == ".", fraction > whole + 1
      {
         at = fraction
         return (.decimal, text(start, at))
      }

      let hex = end(from: start + EffectLexer.HEX_PREFIX, while: EffectLexer.is_hex)
      let is_hex = ["0x", "0X"].contains(text(start, min(start + EffectLexer.HEX_PREFIX, characters.count))) &&
                   hex > start + EffectLexer.HEX_PREFIX
      at = is_hex ? hex : whole
      return (.number, text(start, at))
   }

   /// A text in quotes with its escapes read, or nil when it doesn't end on its line.
   private mutating func quoted(_ column: Int) throws -> String?
   {
      var index = at + 1
      var made = String.UnicodeScalarView()
      var unknown: Unicode.Scalar?

      while index < characters.count, characters[index] != "\"", characters[index] != "\n"
      {
         if characters[index] == "\\"
         {
            index += 1

            guard index < characters.count, characters[index] != "\n" else
            {
               return nil
            }

            let escaped = characters[index]
            unknown = unknown ?? (["n", "\"", "\\"].contains(escaped) ? nil : escaped)
            made.append(escaped == "n" ? "\n" : escaped)
         }
         else
         {
            made.append(characters[index])
         }

         index += 1
      }

      guard index < characters.count, characters[index] == "\"" else
      {
         return nil
      }

      if let unknown
      {
         throw ScriptError("unknown escape \\\(unknown) in a string", file: file, line: line, column: column)
      }

      at = index + 1
      return String(made)
   }
}

extension String
{
   /// The text without spaces at its end.
   var without_end_spaces: String
   {
      let scalars = unicodeScalars
      let last = scalars.lastIndex { !$0.properties.isWhitespace }
      let kept = last.map { scalars[...$0] } ?? scalars[scalars.startIndex..<scalars.startIndex]
      return String(String.UnicodeScalarView(kept))
   }
}
