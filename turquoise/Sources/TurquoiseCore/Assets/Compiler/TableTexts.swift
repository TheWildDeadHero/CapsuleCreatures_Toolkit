/// A text of a text table.
struct TableText
{
   let key: String
   let text: String

   /// Whether the authored line breaks stay; else lines are broken to fit the box.
   let keeps_breaks: Bool

   /// The font it is measured in, by the table's name for it, or nil.
   let font: String?

   /// The table's box, or nil.
   let box: JsonObject?

   /// The files of the table's fonts by their names.
   let fonts: [String: String]

   /// The table's file name, for messages.
   let table: String

   /// The table's language, or nil when it is in every language.
   let language: String?
}

/// An authored line that is wider than its box.
struct WideLine
{
   let key: String

   /// Which line of the text, from 1.
   let line: Int

   /// Its width and the box's, in pixels.
   let width: Int
   let box: Int

   /// Whether it has placeholders of unknown width.
   let is_unsure: Bool
}

/// What the authored lines of a manifest's texts need, compared with their boxes.
struct FitReport
{
   /// Assets of the manifest, its includes and tables.
   var assets = 0

   /// Texts whose authored lines were measured.
   var checked = 0

   /// Lines wider than their box.
   var over = 0

   /// Lines with placeholders of unknown width.
   var with_placeholders = 0

   /// The first of the lines that are too wide.
   var lines: [WideLine] = []
}

/// Reads text tables and compiles their texts.
enum TableTexts
{
   static let SCHEMA = "capsule.texts/1"

   /// The ways lines are broken: as authored, or at spaces.
   static let WRAPS = ["original", "auto"]
   static let DEFAULT_WRAP = WRAPS[1]

   /// Lines of a box that doesn't say.
   static let DEFAULT_LINES = 2

   /// Most lines a fit report lists.
   private static let MAX_LISTED = 500

   private static let KEYS: Set = ["schema", "language", "box", "fonts", "texts", "editor"]
   private static let BOX_KEYS: Set = ["font", "width", "lines"]
   private static let SCROLL = "scroll"

   /// Reads a table's texts.
   static func load(_ path: String) throws -> [TableText]
   {
      let where_ = Files.name(of: path)

      do
      {
         return try read(JsonText.parse(String(decoding: Files.read(path), as: UTF8.self)), path, where_)
      }
      catch let error as ManifestError
      {
         throw error
      }
      catch
      {
         throw ManifestError("text_tables: cannot read \(where_) (\(words(for: error)))")
      }
   }

   /// The texts of a table's data.
   static func read(_ data: Json, _ path: String, _ where_: String) throws -> [TableText]
   {
      guard let table = data.object, table.text("schema") == SCHEMA else
      {
         throw ManifestError("\(where_): schema must be \(JsonText.repr(.string(SCHEMA)))")
      }

      try Manifests.check_keys(data, KEYS, where_)

      guard table["box"].is_null || table.child("box") != nil else
      {
         throw ManifestError("\(where_): box is {\"font\", \"width\", \"lines\"}")
      }

      let box = table.child("box")
      try box.map { _ = try Manifests.check_keys(.object($0), BOX_KEYS, "\(where_): box") }

      guard let texts = table.child("texts") else
      {
         throw ManifestError("\(where_): texts is an object of key -> text")
      }

      let folder = Files.folder(of: path)
      let named = (table.child("fonts") ?? JsonObject()).entries.map { ($0, Files.join(folder, $1.words)) }
      let fonts = Dictionary(named, uniquingKeysWith: { $1 })
      return try texts.entries.map { key, entry in
         try text(key, entry, box, fonts, where_, language: table["language"])
      }
   }

   private static func text(_ key: String, _ value: Json, _ box: JsonObject?, _ fonts: [String: String],
                            _ where_: String, language: Json) throws -> TableText
   {
      let entry = value.text.map { JsonObject([("text", .string($0))]) } ?? value.object

      guard let entry, let text = entry.text("text") else
      {
         throw ManifestError("\(where_): \(key): a text or {\"text\": ...}")
      }

      guard let wrap = entry.get("wrap", missing: .string(DEFAULT_WRAP)).text, WRAPS.contains(wrap) else
      {
         throw ManifestError("\(where_): \(key): wrap is one of \(WRAPS.joined(separator: ", "))")
      }

      let font = entry.get("font", missing: box?["font"] ?? .null)

      guard font.is_null || font.text.map({ fonts[$0] != nil }) == true else
      {
         throw ManifestError("\(where_): \(key): font \(JsonText.repr(font)) is not one of the table's fonts")
      }

      return TableText(key: key, text: text, keeps_breaks: wrap == WRAPS[0], font: font.text, box: box, fonts: fonts,
                       table: where_, language: language.text)
   }

   /// A text's key and its table's language, which the choice of the build's texts depends on.
   typealias Labelled = (key: String, language: String?)

   /// The positions of the texts of the build's language: the one asked for, else the manifest's, else the tables' only
   /// one. A key it lacks takes the fallback language's text.
   static func select(_ texts: [Labelled], _ manifest: JsonObject, language: String? = nil) throws -> [Int]
   {
      let languages = Set(texts.compactMap(\.language)).sorted()
      let listed = languages.joined(separator: ", ")
      var chosen = language ?? manifest.text("language")

      guard chosen != nil || languages.count <= 1 else
      {
         throw ManifestError("text_tables of several languages (\(listed)): name the build's language (the " +
                             "manifest's \"language\" or --language)")
      }

      chosen = chosen.flatMap { $0.isEmpty ? nil : $0 } ?? languages.first

      if let chosen, !languages.isEmpty, !languages.contains(chosen)
      {
         throw ManifestError("no text table is in language \(JsonText.repr(.string(chosen))) (\(listed))")
      }

      var kept = texts.indices.filter { texts[$0].language == nil || texts[$0].language == chosen }
      let fallback = manifest["fallback_language"]

      if !fallback.is_null, fallback.text != chosen
      {
         guard let name = fallback.text, languages.contains(name) else
         {
            throw ManifestError("fallback_language \(JsonText.repr(fallback)) names no text table's language")
         }

         let have = Set(kept.map { texts[$0].key })
         kept += texts.indices.filter { texts[$0].language == name && !have.contains(texts[$0].key) }
      }

      return kept
   }

   /// A line's width in pixels, and whether a placeholder in it could not be measured.
   typealias Line = (width: Int, is_unsure: Bool)

   /// The width of each line. Lines end at line breaks, page breaks, prompts and the scroll control.
   static func lines(_ codes: [Int], _ font: CompiledFont, terms: [Int: [Int]]) -> [Line]
   {
      var lines: [Line] = []
      var line: Line = (0, false)

      for item in TextCodes.items(codes)
      {
         switch item.codes[item.start]
         {
            case TextFormat.NEWLINE, TextFormat.PAGE_BREAK, TextFormat.PROMPT:
               lines.append(line)
               line = (0, false)

            case TextFormat.CONTROL:
               if TextCodes.is_control(item, SCROLL)
               {
                  lines.append(line)
                  line = (0, false)
               }

            case TextFormat.PLACEHOLDER:
               if let term = item.codes.last.flatMap({ terms[$0] }), item.codes.count > 1
               {
                  line.width += term.reduce(0) { $0 + font.width($1) + font.letter_spacing }
               }
               else
               {
                  line.is_unsure = true
               }

            case let code:
               line.width += font.width(code) + font.letter_spacing
         }
      }

      return lines + [line]
   }

   /// Breaks a text's lines at spaces to fit a width, with a page break after so many lines.
   static func wrapped(_ codes: [Int], _ font: CompiledFont, width: Int, lines: Int) -> [Int]
   {
      var out = codes
      var (used, line) = (0, 1)
      var space: Int?
      var place = 0

      while place < out.count, out[place] != TextFormat.END
      {
         let code = out[place]

         switch code
         {
            case TextFormat.NEWLINE, TextFormat.PAGE_BREAK:
               (used, space) = (0, nil)
               line = code == TextFormat.PAGE_BREAK ? 1 : line + 1

            case TextFormat.CONTROL, TextFormat.PLACEHOLDER:
               break

            default:
               space = code == TextFormat.SPACE ? place : space
               used += font.width(code) + font.letter_spacing

               if used > width, let last = space
               {
                  line += 1
                  out[last] = line <= lines ? TextFormat.NEWLINE : TextFormat.PAGE_BREAK
                  line = line <= lines ? line : 1
                  (place, used, space) = (last + 1, 0, nil)
                  continue
               }
         }

         place += TextCodes.length(out, at: place)
      }

      return out
   }

   /// Compiles tables' texts: authored ones are measured, automatic ones wrapped.
   static func compile(_ texts: [TableText], _ game: GameTexts, _ fit: inout FitReport) throws
      -> [(key: String, codes: [Int])]
   {
      var fonts: [String: CompiledFont] = [:]
      return try texts.map { text in
         (text.key, try compile(text, game, &fonts, &fit))
      }
   }

   private static func compile(_ text: TableText, _ game: GameTexts, _ fonts: inout [String: CompiledFont],
                               _ fit: inout FitReport) throws -> [Int]
   {
      let where_ = "\(text.table): \(text.key)"
      let codes = try game.encode(.string(text.text), where_)

      guard let box = text.box, let name = text.font, let path = text.fonts[name] else
      {
         return codes
      }

      let font = try fonts[path] ?? AssetValues.placed(where_) { try FontCompiler.load(path, game.page) }
      fonts[path] = font
      let missing = Set(TextCodes.glyphs(codes)).filter { font.glyphs[$0] == nil }.sorted()

      guard missing.isEmpty else
      {
         let shown = missing.map { game.page.decode([$0]) }.joined(separator: ", ")
         throw ManifestError("\(where_): the font \(JsonText.repr(.string(name))) has no glyph for \(shown)")
      }

      guard let width = box.integer("width"), width > 0 else
      {
         return codes
      }

      guard text.keeps_breaks else
      {
         return wrapped(codes, font, width: width, lines: box.integer("lines") ?? DEFAULT_LINES)
      }

      let lines = lines(codes, font, terms: game.terms)
      fit.checked += 1
      fit.with_placeholders += lines.count { $0.is_unsure }
      let wide = lines.enumerated().filter { $0.element.width > width }.map {
         WideLine(key: text.key, line: $0.offset + 1, width: $0.element.width, box: width,
                  is_unsure: $0.element.is_unsure)
      }

      fit.over += wide.count
      fit.lines += wide.prefix(max(0, MAX_LISTED - fit.lines.count))
      return codes
   }
}
