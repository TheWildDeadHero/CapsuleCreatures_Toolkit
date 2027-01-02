import Foundation

/// One language's code page: which 8-bit glyph code each character has.
public final class CodePage
{
   /// Manifest schema of a code page.
   public static let SCHEMA = "capsule.codepage/1"

   /// What a text may hold besides characters.
   public struct Markup
   {
      /// The placeholders allowed.
      public var placeholders: Set<String> = []

      /// Every placeholder's argument, also of those not allowed here, for the messages.
      public var known = TextFormat.PLACEHOLDERS

      /// The texts of {@concept} terms: a text, or {"one": text, "many": text}.
      public var terms = JsonObject()

      /// Whether controls such as {prompt} are allowed.
      public var controls = false

      public init() {}

      /// The markup of a game's field texts: its own placeholders, and controls.
      public static func field(_ arguments: [String: Int], terms: JsonObject = JsonObject()) -> Markup
      {
         var made = Markup()
         made.placeholders = Set(arguments.keys)
         made.known = arguments
         made.terms = terms
         made.controls = true
         return made
      }
   }

   private typealias Scalars = [Unicode.Scalar]

   private static let KEYS: Set = ["schema", "id", "name", "ranges", "map", "aliases", "names", "editor"]
   private static let RANGE_KEYS: Set = ["first", "chars"]
   private static let DIGITS = "0123456789"
   private static let HEX_PREFIX = "0x"
   private static let TERM_FORMS = ["one", "many"]
   private static let UNMAPPED = "\u{FFFD}"

   /// The language.
   public let id: String

   /// The page's display name.
   public let name: String

   /// The character of each code.
   public private(set) var characters: [Int: String] = [:]

   /// The codes of each named glyph ({#name}).
   public private(set) var named_glyphs: [String: [Int]] = [:]

   /// Code points of characters and aliases, with their codes.
   private var table: [Scalars: [Int]] = [:]

   /// Code points of the table's longest text.
   private var longest = 1

   /// Reads and checks a parsed code page.
   /// - Parameter where_: what messages call it, such as its file's name.
   public init(_ data: JsonObject, _ where_: String = "code page") throws
   {
      let unknown = data.keys.filter { !CodePage.KEYS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): unknown keys \(JsonText.repr(Json.strings(unknown)))")
      }

      guard data.text("schema") == CodePage.SCHEMA else
      {
         throw ManifestError("\(where_): schema must be \(JsonText.repr(CodePage.SCHEMA))")
      }

      guard let id = data.text("id"), !id.isEmpty else
      {
         throw ManifestError("\(where_): needs an id (the language)")
      }

      self.id = id
      let given_name = data.get("name", missing: .string(id))
      name = given_name.text ?? JsonText.repr(given_name)
      try read_characters(data, where_)
      try check_fixed_codes(where_)
      longest = table.keys.map(\.count).max() ?? 1
      try read_aliases(data, where_)
      try read_names(data, where_)
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func code(_ value: Json, _ where_: String) throws -> Int
   {
      var code = value.integer

      if let text = value.text, text.lowercased().hasPrefix(HEX_PREFIX)
      {
         code = PythonNumber.parse(text)
      }

      guard let code, (0...TextFormat.MAX_GLYPH_CODE).contains(code) else
      {
         let highest = hex(TextFormat.MAX_GLYPH_CODE)
         throw ManifestError("\(where_): code \(JsonText.repr(value)) must be 0x00-\(highest) (\"0x..\" or a number)")
      }

      return code
   }

   /// A code as messages show it, such as 0x0A.
   private static func hex(_ code: Int) -> String { HEX_PREFIX + hex_digits(code) }

   private static func hex_digits(_ code: Int) -> String { String(format: "%02X", code) }

   private static func character(_ value: Json, _ where_: String) throws -> String
   {
      guard let text = value.text, !text.isEmpty else
      {
         throw ManifestError("\(where_): a character must be a non-empty string")
      }

      // Swift compares equivalent texts as equal, so the code points decide.
      guard Scalars(text.precomposedStringWithCanonicalMapping.unicodeScalars) == Scalars(text.unicodeScalars) else
      {
         throw ManifestError("\(where_): character \(JsonText.repr(text)) is not NFC-normalised")
      }

      guard !text.unicodeScalars.contains("\n") else
      {
         throw ManifestError("\(where_): the newline is not a character (it is always \(hex(TextFormat.NEWLINE)))")
      }

      return text
   }

   private func read_characters(_ data: JsonObject, _ where_: String) throws
   {
      guard let ranges = data.get("ranges", missing: []).array else
      {
         throw ManifestError("\(where_): ranges is a list")
      }

      for (i, value) in ranges.items.enumerated()
      {
         let at = "\(where_): ranges[\(i)]"

         guard let range = value.object, range.keys.allSatisfy(CodePage.RANGE_KEYS.contains),
               let listed = range.text("chars") else
         {
            throw ManifestError("\(at): {\"first\": \"0x..\", \"chars\": \"...\"}")
         }

         let first = try CodePage.code(range["first"], at)

         for (k, scalar) in listed.unicodeScalars.enumerated()
         {
            let code = try CodePage.code(.int(first + k), "\(at) character \(k)")
            try add(code, CodePage.character(.string(String(scalar)), at), at)
         }
      }

      guard let single = data.get("map", missing: .object(JsonObject())).object else
      {
         throw ManifestError("\(where_): map is an object of code -> character")
      }

      for (code, value) in single.entries
      {
         let at = "\(where_): map \(code)"
         try add(CodePage.code(.string(code), "\(where_): map"), CodePage.character(value, at), at)
      }
   }

   private func add(_ code: Int, _ character: String, _ where_: String) throws
   {
      if let other = characters[code]
      {
         throw ManifestError("\(where_): code \(CodePage.hex(code)) is given twice (\(JsonText.repr(other)) and " +
                             "\(JsonText.repr(character)))")
      }

      let key = Scalars(character.unicodeScalars)

      if let other = table[key]
      {
         throw ManifestError("\(where_): character \(JsonText.repr(character)) is given twice " +
                             "(\(CodePage.hex(other[0])) and \(CodePage.hex(code)))")
      }

      characters[code] = character
      table[key] = [code]
   }

   private func check_fixed_codes(_ where_: String) throws
   {
      guard table[[" "]] == [TextFormat.SPACE] else
      {
         throw ManifestError("\(where_): the space must be code \(CodePage.hex(TextFormat.SPACE))")
      }

      for (i, digit) in CodePage.DIGITS.unicodeScalars.enumerated()
      {
         guard table[[digit]] == [TextFormat.DIGIT_ZERO + i] else
         {
            throw ManifestError("\(where_): the digit \(JsonText.repr(String(digit))) must be code " +
                                CodePage.hex(TextFormat.DIGIT_ZERO + i))
         }
      }
   }

   private func read_aliases(_ data: JsonObject, _ where_: String) throws
   {
      guard let aliases = data.get("aliases", missing: .object(JsonObject())).object else
      {
         throw ManifestError("\(where_): aliases is an object of text -> mapped text")
      }

      var folded: [Scalars: [Int]] = [:]

      for (source, target) in aliases.entries
      {
         let at = "\(where_): alias \(JsonText.repr(source))"
         let key = Scalars(try CodePage.character(.string(source), at).unicodeScalars)

         guard table[key] == nil else
         {
            throw ManifestError("\(at): the character is mapped itself")
         }

         folded[key] = try codes(of: Scalars(CodePage.character(target, at).unicodeScalars), at)
      }

      table.merge(folded) { $1 }
      longest = max(longest, folded.keys.map(\.count).max() ?? 0)
   }

   private func read_names(_ data: JsonObject, _ where_: String) throws
   {
      guard let named = data.get("names", missing: .object(JsonObject())).object else
      {
         throw ManifestError("\(where_): names is an object of name -> [codes]")
      }

      for (name, value) in named.entries
      {
         let at = "\(where_): name \(JsonText.repr(name))"

         guard TextFormat.is_name(name, allows_part: false) else
         {
            throw ManifestError("\(at): a glyph name is a lower-case identifier")
         }

         guard let codes = value.array, codes.count > 0 else
         {
            throw ManifestError("\(at): a list of codes")
         }

         named_glyphs[name] = try codes.items.map { try CodePage.code($0, at) }
      }
   }

   // -- what the page holds ------------------------------------------------------------------------------------------

   /// The codes of characters, which the page's font must have.
   public var glyph_codes: [Int] { characters.keys.sorted() }

   /// The codes only named glyphs have.
   public var named_codes: [Int] { Set(named_glyphs.values.joined()).subtracting(characters.keys).sorted() }

   /// The lowest code a font for this page covers, and how many follow it, gaps included.
   public var font_span: (first: Int, count: Int)
   {
      let codes = glyph_codes + named_codes
      let first = codes.min() ?? 0
      return (first, (codes.max() ?? 0) - first + 1)
   }

   // -- encoding -----------------------------------------------------------------------------------------------------

   private func match(_ text: Scalars, at position: Int) -> (codes: [Int], length: Int)?
   {
      for length in stride(from: min(longest, text.count - position), to: 0, by: -1)
      {
         if let codes = table[Scalars(text[position..<position + length])]
         {
            return (codes, length)
         }
      }

      return nil
   }

   private func codes(of text: Scalars, _ where_: String) throws -> [Int]
   {
      var found: [Int] = []
      var position = 0

      while position < text.count
      {
         let next = try matched(text, at: position, where_)
         found += next.codes
         position += next.length
      }

      return found
   }

   private func matched(_ text: Scalars, at position: Int, _ where_: String) throws -> (codes: [Int], length: Int)
   {
      guard let found = match(text, at: position) else
      {
         let character = CodePage.text(CodePage.with_marks(text, at: position))
         throw ManifestError("\(where_): character \(JsonText.repr(character)) is not in the code page " +
                             JsonText.repr(id))
      }

      return found
   }

   /// The character at a position with the combining marks after it.
   private static func with_marks(_ text: Scalars, at position: Int) -> Scalars
   {
      let marks = text[(position + 1)...].prefix { $0.properties.canonicalCombiningClass != .notReordered }
      return [text[position]] + marks
   }

   private static func text(_ scalars: some Sequence<Unicode.Scalar>) -> String
   {
      var made = String.UnicodeScalarView()
      made.append(contentsOf: scalars)
      return String(made)
   }

   private static func normalized(_ text: String) -> Scalars
   {
      return Scalars(text.precomposedStringWithCanonicalMapping.unicodeScalars)
   }

   /// A plain line as the page encodes it, piece by piece: the codes are nil where it has none. Markup counts as
   /// characters.
   func pieces(of line: String) -> [(text: String, codes: [Int]?)]
   {
      let scalars = CodePage.normalized(line)
      var pieces: [(text: String, codes: [Int]?)] = []
      var position = 0

      while position < scalars.count
      {
         let found = match(scalars, at: position)
         let length = found?.length ?? CodePage.with_marks(scalars, at: position).count
         pieces.append((CodePage.text(scalars[position..<position + length]), found?.codes))
         position += length
      }

      return pieces
   }

   /// The characters of a text the page lacks, each once, in order.
   /// - Parameter skipped: characters that are never missing: newlines and, where a text may hold markup, braces.
   public func missing(in text: String, skipped: Set<Unicode.Scalar> = ["\n", "{", "}"]) -> [String]
   {
      let scalars = CodePage.normalized(text)
      var found: [String] = []
      var position = 0

      while position < scalars.count
      {
         if skipped.contains(scalars[position])
         {
            position += 1
         }
         else if let next = match(scalars, at: position)
         {
            position += next.length
         }
         else
         {
            let character = CodePage.with_marks(scalars, at: position)
            position += character.count
            found.append(CodePage.text(character))
         }
      }

      return found.distinct()
   }

   /// A text's codes, ending with the end code.
   /// - Parameter markup: what braces may hold, or nil when they are plain characters.
   public func encode(_ value: Json, _ where_: String, _ markup: Markup? = Markup()) throws -> [Int]
   {
      guard let given = value.text else
      {
         throw ManifestError("\(where_): text must be a string")
      }

      var text = CodePage.normalized(given)
      text = try markup.map { try CodePage.expand_terms(text, where_, $0.terms) } ?? text
      var codes: [Int] = []
      var position = 0

      while position < text.count
      {
         if text[position] == "{", let markup
         {
            let end = text[position...].firstIndex(of: "}")

            // An opening brace that never closes reads as an empty name, which nothing allows.
            let name = end.map { CodePage.text(text[(position + 1)..<$0]) } ?? ""
            codes += try item(name, markup, where_)
            position = (end ?? position) + 1
         }
         else if text[position] == "\n"
         {
            codes.append(TextFormat.NEWLINE)
            position += 1
         }
         else
         {
            let next = try matched(text, at: position, where_)
            codes += next.codes
            position += next.length
         }
      }

      return codes + [TextFormat.END]
   }

   /// The codes of what stands between braces.
   private func item(_ name: String, _ markup: Markup, _ where_: String) throws -> [Int]
   {
      if markup.controls, let control = TextFormat.CONTROLS[name]
      {
         return [control]
      }

      if name.hasPrefix("#")
      {
         guard let codes = named_glyphs[String(name.dropFirst())] else
         {
            let known = named_glyphs.isEmpty ? "none" : named_glyphs.keys.sorted().joined(separator: ", ")
            throw ManifestError("\(where_): unknown glyph {\(name)} (the code page " +
                                "\(JsonText.repr(id)) names \(known))")
         }

         return codes
      }

      let argument = markup.known[name]
      let base = String(name.prefix { $0 != ":" })

      if markup.controls, argument == nil, let control = TextFormat.CONTROL_CODES[base]
      {
         return try TextFormat.control_codes(base, control, String(name.dropFirst(base.count + 1)), where_)
      }

      guard let argument, markup.placeholders.contains(name) else
      {
         let listed = markup.placeholders.sorted().map { "{\($0)}" }.joined(separator: ", ")
         throw ManifestError("\(where_): \(argument == nil ? "unknown placeholder" : "placeholder") {\(name)} is not " +
                             "available here" +
                             (listed.isEmpty ? " (no placeholders here)" : " (available: \(listed))"))
      }

      return [TextFormat.PLACEHOLDER, argument]
   }

   /// A text with its {@concept} terms written out.
   static func written_out(_ text: String, _ where_: String, _ terms: JsonObject) throws -> String
   {
      return self.text(try expand_terms(Scalars(text.unicodeScalars), where_, terms))
   }

   /// Replaces {@concept} and {@concept:many} with the terms' texts.
   private static func expand_terms(_ text: Scalars, _ where_: String, _ terms: JsonObject) throws -> Scalars
   {
      var expanded: Scalars = []
      var position = 0

      while position < text.count
      {
         guard text[position] == "{", position + 1 < text.count, text[position + 1] == "@" else
         {
            expanded.append(text[position])
            position += 1
            continue
         }

         guard let end = text[position...].firstIndex(of: "}") else
         {
            throw ManifestError("\(where_): term \(JsonText.repr(self.text(text[position...]))) has no closing brace")
         }

         let parts = self.text(text[(position + 2)..<end]).split(separator: ":", maxSplits: 1,
                                                                  omittingEmptySubsequences: false).map(String.init)
         expanded += normalized(try term(parts[0], parts.count > 1 ? parts[1] : "", where_, terms))
         position = end + 1
      }

      return expanded
   }

   private static func term(_ concept: String, _ written_form: String, _ where_: String,
                            _ terms: JsonObject) throws -> String
   {
      let form = written_form.isEmpty ? TERM_FORMS[0] : written_form
      let given = terms[concept]

      guard !given.is_null else
      {
         throw ManifestError("\(where_): unknown term {@\(concept)}" + (terms.count == 0 ? " (no terms here)" : ""))
      }

      guard TERM_FORMS.contains(form) else
      {
         throw ManifestError("\(where_): term {@\(concept):\(form)}: the form is one of " +
                             TERM_FORMS.joined(separator: ", "))
      }

      // A plain text is the one form.
      guard let text = given.object?.text(form) ?? (form == TERM_FORMS[0] ? given.text : nil) else
      {
         throw ManifestError("\(where_): term {@\(concept)} has no \(JsonText.repr(form)) form")
      }

      return text
   }

   /// The codes of a character or alias as the page writes it, or nil.
   func codes(of character: String) -> [Int]? { table[Array(character.unicodeScalars)] }

   /// The text of codes, for previews: placeholders by name, control escapes left out.
   /// - Parameter field: the game's own placeholders; without them they show as {80}, ...
   public func decode(_ codes: [Int], field: [String: Int] = [:]) -> String
   {
      var names: [Int: String] = [:]

      for (name, argument) in TextFormat.PLACEHOLDERS.merging(field, uniquingKeysWith: { $1 })
      {
         names[argument] = name
      }

      var text = ""
      var rest = codes.prefix { $0 != TextFormat.END }[...]

      while let code = rest.popFirst()
      {
         switch code
         {
            case TextFormat.NEWLINE:
               text += "\n"

            case TextFormat.PLACEHOLDER:
               let argument = rest.popFirst() ?? TextFormat.END
               text += "{\(names[argument] ?? CodePage.hex_digits(argument))}"

            case TextFormat.CONTROL:
               let control = rest.popFirst()
               let found = TextFormat.CONTROL_CODES.values.first { $0.code == control }
               rest = rest.dropFirst(found?.widths.reduce(0, +) ?? 0)

            case TextFormat.PROMPT:
               text += "{prompt}"

            case TextFormat.PAGE_BREAK:
               text += "{page}"

            default:
               text += characters[code] ?? CodePage.UNMAPPED
         }
      }

      return text
   }
}
