import Foundation

/// A text of a table as the editor shows it.
struct TextRow
{
   let key: String
   let text: String

   /// How its lines are broken.
   let wrap: String

   /// The font it names, or nil for the box's.
   let font: String?
}

/// Reads and changes a text table. Run the changes inside an edit of its document.
enum TextTableEdits
{
   private static let TEXTS = "texts"
   private static let BOX = "box"
   private static let FONTS = "fonts"
   private static let LANGUAGE = "language"
   private static let LANGUAGE_PATTERN = "^[A-Za-z0-9][A-Za-z0-9_-]*$"

   /// Opens a table; saving it keeps the file's layout.
   static func open(_ path: String) throws -> Document
   {
      do
      {
         return try Document.open(path, schema: TableTexts.SCHEMA, keeps_layout: true)
      }
      catch
      {
         throw DocumentError("cannot read \(path): \(words(for: error))")
      }
   }

   private static func texts(_ table: Document) -> JsonObject { table.data.child(TEXTS) ?? JsonObject() }

   private static func row(_ key: String, _ value: Json) -> TextRow?
   {
      if let text = value.text
      {
         return TextRow(key: key, text: text, wrap: TableTexts.DEFAULT_WRAP, font: nil)
      }

      return value.object.map {
         TextRow(key: key, text: $0.get("text", missing: "").words,
                 wrap: $0.get("wrap", missing: .string(TableTexts.DEFAULT_WRAP)).words, font: $0.text("font"))
      }
   }

   /// The table's texts in the file's order.
   static func rows(_ table: Document) -> [TextRow] { texts(table).entries.compactMap(row) }

   /// One text of the table.
   static func entry(_ table: Document, _ key: String) throws -> TextRow
   {
      guard texts(table).has(key), let found = row(key, texts(table)[key]) else
      {
         throw missing(key)
      }

      return found
   }

   private static func missing(_ key: String) -> DocumentError
   {
      return DocumentError("the table has no text \(JsonText.repr(key))")
   }

   /// The box the table's texts are for; empty when it has none.
   static func box(_ table: Document) -> JsonObject { table.data.child(BOX) ?? JsonObject() }

   /// The names of the table's fonts.
   static func fonts(_ table: Document) -> [String] { table.data.child(FONTS)?.keys ?? [] }

   /// The file of a font of the table, the box's font for nil; nil when there is none.
   static func font_path(_ table: Document, _ name: String?) -> String?
   {
      let relative = (name ?? box(table).text("font")).flatMap { table.data.child(FONTS)?.text($0) }
      return relative.map { Files.join(Files.folder(of: table.path), $0) }
   }

   /// Checks the table with the engine's rules.
   private static func check(_ table: Document) throws
   {
      do
      {
         _ = try TableTexts.read(.object(table.data), table.path, Files.name(of: table.path))
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   private static func check_key(_ key: String) throws
   {
      do
      {
         _ = try AssetKeys.hash(.string(key))
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// Changes a text.
   static func set_text(_ table: Document, _ key: String, _ text: String) throws
   {
      guard texts(table).has(key) else
      {
         throw missing(key)
      }

      if let entry = texts(table).child(key)
      {
         entry["text"] = .string(text)
      }
      else
      {
         texts(table)[key] = .string(text)
      }

      try check(table)
   }

   /// A text's entry as an object, so it can hold more than its text.
   private static func object(_ table: Document, _ key: String) throws -> JsonObject
   {
      let value = texts(table)[key]

      guard let entry = value.object ?? value.text.map({ JsonObject([("text", .string($0))]) }) else
      {
         throw missing(key)
      }

      texts(table)[key] = .object(entry)
      return entry
   }

   /// Sets how a text's lines are broken.
   static func set_wrap(_ table: Document, _ key: String, _ wrap: String) throws
   {
      guard TableTexts.WRAPS.contains(wrap) else
      {
         throw DocumentError("wrap is one of \(TableTexts.WRAPS.joined(separator: ", "))")
      }

      guard texts(table).has(key) else
      {
         throw missing(key)
      }

      if texts(table)[key].text == nil || wrap != TableTexts.DEFAULT_WRAP
      {
         try object(table, key)["wrap"] = .string(wrap)
         try check(table)
      }
   }

   /// Sets the font a text is measured in; nil: the box's.
   static func set_text_font(_ table: Document, _ key: String, _ font: String?) throws
   {
      guard texts(table).has(key) else
      {
         throw missing(key)
      }

      if let font
      {
         try object(table, key)["font"] = .string(font)
      }
      else if texts(table)[key].text == nil
      {
         try object(table, key).remove("font")
      }
      else
      {
         return
      }

      try check(table)
   }

   /// Adds a text.
   /// - Parameter keys: keys the other tables of the language use.
   static func add_text(_ table: Document, _ key: String, _ text: String = "", wrap: String? = nil,
                        keys: Set<String> = []) throws
   {
      let texts = table.data.child_or_new(TEXTS)
      try check_key(key)

      guard !texts.has(key), !keys.contains(key) else
      {
         throw DocumentError("there is a text \(JsonText.repr(key)) already")
      }

      let is_plain = wrap == nil || wrap == TableTexts.DEFAULT_WRAP
      texts[key] = is_plain ? .string(text) : ["text": .string(text), "wrap": .optional(wrap)]
      try check(table)
   }

   /// Removes a text.
   static func remove_text(_ table: Document, _ key: String) throws
   {
      guard texts(table).has(key) else
      {
         throw missing(key)
      }

      texts(table).remove(key)
   }

   /// Changes a text's key; it keeps its place.
   static func rename_text(_ table: Document, _ old: String, to new: String, keys: Set<String> = []) throws
   {
      guard texts(table).has(old) else
      {
         throw missing(old)
      }

      try check_key(new)

      guard new == old || !texts(table).has(new) && !keys.contains(new) else
      {
         throw DocumentError("there is a text \(JsonText.repr(new)) already")
      }

      table.data[TEXTS] = .object(JsonObject(texts(table).entries.map { ($0 == old ? new : $0, $1) }))
   }

   /// Sets the table's box; nil leaves a value out.
   static func set_box(_ table: Document, font: String?, width: Int?, lines: Int?) throws
   {
      let box = JsonObject(font.map { [("font", .string($0))] } ?? [])

      for (key, value) in [("width", width), ("lines", lines)]
      {
         guard let value else
         {
            continue
         }

         guard value >= 0 else
         {
            throw DocumentError("the box's \(key) is a number of pixels or lines")
         }

         box[key] = .int(value)
      }

      if box.count > 0
      {
         table.data[BOX] = .object(box)
      }
      else
      {
         table.data.remove(BOX)
      }

      try check(table)
   }

   /// Sets the table's language; without one it is in every language of its manifest.
   static func set_language(_ table: Document, _ language: String?) throws
   {
      if let language, !language.isEmpty
      {
         guard language.range(of: LANGUAGE_PATTERN, options: .regularExpression) != nil else
         {
            throw DocumentError("\(JsonText.repr(language)) is not a language code (letters, digits, - or _)")
         }

         table.data[LANGUAGE] = .string(language)
      }
      else
      {
         table.data.remove(LANGUAGE)
      }

      try check(table)
   }

   /// Sets the file of one of the table's fonts, relative to the table; nil removes it.
   static func set_font_file(_ table: Document, _ name: String, _ relative: String?) throws
   {
      let fonts = table.data.child_or_new(FONTS)

      if let relative
      {
         fonts[name] = .string(relative)
      }
      else
      {
         fonts.remove(name)
      }

      try check(table)
   }
}
