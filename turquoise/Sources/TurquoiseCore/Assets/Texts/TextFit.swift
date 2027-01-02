/// One authored line of a text in its box.
struct LineFit
{
   /// Which line it is, from 1.
   let number: Int

   /// Its width in pixels. Placeholders for terms count, others don't.
   let width: Int
   let box: Int

   /// Whether it has a placeholder that isn't counted: the game's text may be longer.
   let is_unsure: Bool

   /// Its text, or nothing when it can't be told which part of the text it is.
   let text: String

   var is_over: Bool { width > box }
}

/// A text checked against its table's box with the engine's rules.
struct TextFit
{
   let key: String

   /// Why it doesn't compile, or nil.
   var error: String?

   /// Its codes, broken to the box when its lines are; empty when it can't be encoded.
   var codes: [Int] = []

   /// The lines measured, of a text that keeps its line breaks.
   var lines: [LineFit] = []

   /// The box's width in pixels; 0: none, so nothing is measured.
   var box_width = 0

   /// The font's file, or nil.
   var font: String?

   var over: [LineFit] { lines.filter(\.is_over) }

   init(key: String)
   {
      self.key = key
   }

   /// Checks one text of a table.
   init(_ row: TextRow, of table: Document, _ settings: TextSettings)
   {
      self.init(key: row.key)
      let where_ = "\(Files.name(of: table.path)): \(row.key)"

      do
      {
         codes = try settings.encode(row.text, where_)
         try measure(row, table, settings, where_)
      }
      catch
      {
         self.error = words(for: error)
      }
   }

   private mutating func measure(_ row: TextRow, _ table: Document, _ settings: TextSettings, _ where_: String) throws
   {
      let box = TextTableEdits.box(table)

      guard box.count > 0, let name = row.font ?? box.text("font"),
            let path = TextTableEdits.font_path(table, name) else
      {
         return
      }

      font = path
      let compiled: CompiledFont

      do
      {
         compiled = try settings.font(path)
      }
      catch
      {
         throw DocumentError("\(where_): \(words(for: error))")
      }

      let missing = Set(TextCodes.glyphs(codes)).filter { compiled.glyphs[$0] == nil }.sorted()

      guard missing.isEmpty else
      {
         let shown = missing.map { settings.page.decode([$0]) }.joined(separator: ", ")
         throw DocumentError("\(where_): the font \(JsonText.repr(name)) has no glyph for \(shown)")
      }

      box_width = box.integer("width") ?? 0

      guard box_width > 0 else
      {
         return
      }

      guard row.wrap == TableTexts.WRAPS[0] else
      {
         codes = TableTexts.wrapped(codes, compiled, width: box_width,
                                    lines: box.integer("lines") ?? TableTexts.DEFAULT_LINES)
         return
      }

      let measured = TableTexts.lines(codes, compiled, terms: settings.game.terms)
      let texts = TextMarkup.lines(row.text)
      lines = measured.enumerated().map { index, line in
         LineFit(number: index + 1, width: line.width, box: box_width, is_unsure: line.is_unsure,
                 text: texts.count == measured.count ? texts[index] : "")
      }
   }
}

/// All texts of a table against its box.
struct TableFit
{
   /// Texts measured.
   var checked = 0

   /// Lines wider than the box, and lines with placeholders that aren't counted.
   var over = 0
   var with_placeholders = 0

   /// The texts that don't fit or don't compile.
   var problems: [TextFit] = []

   init(_ table: Document, _ settings: TextSettings)
   {
      for row in TextTableEdits.rows(table)
      {
         let fit = TextFit(row, of: table, settings)
         checked += fit.lines.isEmpty ? 0 : 1
         over += fit.over.count
         with_placeholders += fit.lines.count { $0.is_unsure }
         problems += fit.error == nil && fit.over.isEmpty ? [] : [fit]
      }
   }
}
