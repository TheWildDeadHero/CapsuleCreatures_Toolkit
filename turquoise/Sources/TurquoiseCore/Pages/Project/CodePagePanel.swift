import Foundation

/// The game's code page: which code each character of its language has, and the characters its texts use that the page
/// lacks.
final class CodePagePanel: ProjectPanel
{
   /// The keys of its controls.
   enum Key
   {
      static let GRID = "grid"
      static let MISSING = "missing"
      static let ALIASES = "aliases"
   }

   private static let SIDE = 16
   private static let ZOOM = 4
   private static let LISTS_WIDTH = 380.0
   private static let CHARACTER_WIDTH = 160.0

   /// Places shown of those that use a missing character.
   private static let USES_SHOWN = 3

   private static let INK: [UInt8] = [24, 24, 32]
   private static let SHADOW: [UInt8] = [150, 150, 165]
   private static let PAPER: [UInt8] = [255, 255, 255]
   private static let FREE: [UInt8] = [226, 226, 226]
   private static let CONTROL: [UInt8] = [196, 196, 210]
   private static let NO_GLYPH: [UInt8] = [240, 190, 190]

   /// The game's own page, or nil: it uses the engine's.
   private var file: Document?

   /// Why its own page is not shown.
   private var remark = ""
   private var page: CodePage?
   private var font: CellFont?
   private var font_problem: String?
   private var missing = OrderedMap<String, [String]>([])

   private var code = 0
   private var picked_missing: String?
   private var picked_alias: Int?

   override var document: Document? { file }

   override func appear()
   {
      open()
      read()
   }

   private func open()
   {
      let path = try? GameCodePage.path(game.document)

      if let file, file.path == path
      {
         return
      }

      do
      {
         file = try GameCodePage.open(game.document)
      }
      catch
      {
         file = nil
         remark = words(for: error)
      }
   }

   /// Reads the page as it is edited, the fonts and the game's texts.
   private func read()
   {
      do
      {
         page = try file.map { try CodePageEdits.check($0.data) } ?? GameCodePage.engine_page(game.engine)
      }
      catch
      {
         // A page the engine refuses: its own is shown until it is corrected.
         remark = words(for: error)
         page = try? GameCodePage.engine_page(game.engine)
      }

      font = try? GameCodePage.font(game.document, engine: game.engine)
      font_problem = page.flatMap { GameCodePage.font_problem(game.document, $0, engine: game.engine) }
      missing = page.flatMap { try? GameCodePage.missing(game.document, $0, engine: game.engine) } ?? OrderedMap([])
   }

   /// Runs a change of the page.
   private func change(_ title: String, _ work: (Document) throws -> Void)
   {
      attempt(title)
      {
         if let file
         {
            try work(file)
         }
      }

      read()
      refresh()
   }

   private func give_own()
   {
      attempt("Own code page")
      {
         let path = try GameCodePage.give_own(game.document, engine: game.engine)
         say("Wrote \(Files.name(of: path)); the project now names it (save the project)")
      }

      appear()
      refresh()
   }

   private func set(_ character: String)
   {
      if character.isEmpty
      {
         return clear()
      }

      if page?.characters[code] != character.precomposedStringWithCanonicalMapping
      {
         change("Set \(CodePageEdits.name(code))") { try CodePageEdits.set($0, code, character) }
      }
   }

   private func clear()
   {
      if page?.characters[code] != nil
      {
         change("Unset \(CodePageEdits.name(code))") { try CodePageEdits.clear($0, code) }
      }
   }

   private func add_alias(_ given: String?)
   {
      guard let text = given ?? host.ask_text("Alias", "Text to replace (such as a curly quote):", start: ""),
            let target = host.ask_text("Alias", "\(JsonText.repr(text)) is written as (characters of the page):",
                                       start: "") else
      {
         return
      }

      change("Alias") { try CodePageEdits.set_alias($0, text, target) }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   /// A character with its code points and its Unicode name.
   static func describe(_ character: String) -> String
   {
      let points = character.unicodeScalars.map { String(format: "U+%04X", $0.value) }.joined(separator: " ")
      let name = character.unicodeScalars.first?.properties.name ?? ""
      return "\(character)  \(points) \(name)".trimmed
   }

   private func description(_ code: Int) -> String
   {
      let name = CodePageEdits.name(code)

      if code > TextFormat.MAX_GLYPH_CODE
      {
         return "\(name): a text control code"
      }

      guard let character = page?.characters[code] else
      {
         return "\(name): no character"
      }

      return "\(name): \(CodePagePanel.describe(character))" +
             (font?.cell(character) == nil ? " (the font has no glyph for it)" : "")
   }

   /// The 256 codes with their glyphs, 16 in a row.
   private func grid_image() -> PixelImage
   {
      let (side, cell) = (CodePagePanel.SIDE, CellFont.CELL)
      var image = PixelImage(w: side * cell, h: side * cell)

      for code in 0..<side * side
      {
         let character = page?.characters[code]
         let glyph = character.flatMap { font?.cell($0) }
         let is_control = code > TextFormat.MAX_GLYPH_CODE
         let paper = is_control ? CodePagePanel.CONTROL
                     : character == nil ? CodePagePanel.FREE
                     : glyph == nil ? CodePagePanel.NO_GLYPH : CodePagePanel.PAPER

         for pixel in 0..<cell * cell
         {
            let value = glyph?[pixel] ?? 0
            let color = value == CellFont.INK ? CodePagePanel.INK
                        : value == CellFont.SHADOW ? CodePagePanel.SHADOW : paper
            let (x, y) = (code % side * cell + pixel % cell, code / side * cell + pixel / cell)
            let start = (y * image.w + x) * PixelImage.RGBA_BYTES
            image.rgba.replaceSubrange(start..<start + PixelImage.RGBA_BYTES, with: color + [PixelImage.OPAQUE])
         }
      }

      return image
   }

   private func grid() -> Node
   {
      let (side, cell) = (CodePagePanel.SIDE, CellFont.CELL)
      var picture = PixelPicture(grid_image(), zoom: CodePagePanel.ZOOM)
      picture.line_step = cell
      picture.frames = [CellArea(code % side * cell, code / side * cell, cell, cell)]
      picture.on_event = { [weak self] event in
         let place = { (x: Int, y: Int) -> Int? in
            (0..<side * cell).contains(x) && (0..<side * cell).contains(y) ? y / cell * side + x / cell : nil
         }

         switch event
         {
            case .press(_, let x, let y):
               if let picked = place(x, y)
               {
                  self?.code = picked
                  self?.refresh()
               }

            case .hover(let x, let y):
               if let self, let code = place(x, y)
               {
                  self.say(self.description(code))
               }

            default:
               break
         }
      }
      return .scroll(Node(.picture(picture)).with(key: Key.GRID)).with(fills: true)
   }

   private func missing_list(_ is_own: Bool) -> Node
   {
      let entries = missing.entries.map { character, uses in
         let more = uses.count > CodePagePanel.USES_SHOWN ? " and \(uses.count - CodePagePanel.USES_SHOWN) more" : ""
         return ListEntry(character, CodePagePanel.describe(character),
                          detail: uses.prefix(CodePagePanel.USES_SHOWN).joined(separator: "; ") + more,
                          tip: uses.joined(separator: "\n"))
      }
      let list = Node(.list(EntryList(entries, selected: picked_missing) { [weak self] in
         self?.picked_missing = $0
         self?.refresh()
      })).with(key: Key.MISSING, fills: true)
      let can_change = is_own && picked_missing.map(missing.contains) == true

      return .group("Characters the game's texts use that the page lacks", .column(
         entries.isEmpty ? .label("None: the page has every character the texts use.", .muted) : list,
         .row(.button("Give it the selected code")
              { [weak self] in
                 self?.picked_missing.map { self?.set($0) }
              }.with(tip: "The code selected on the left gets the character picked in this list",
                     enabled: can_change && code <= TextFormat.MAX_GLYPH_CODE),
              .button("Alias...") { [weak self] in self?.add_alias(self?.picked_missing) }
                 .with(tip: "Write the character with others the page has, such as a curly quote as '",
                       enabled: can_change)))).with(fills: true)
   }

   private func alias_list(_ is_own: Bool) -> Node
   {
      let aliases = (file?.data.child("aliases") ?? JsonObject()).entries.map { ($0, $1.words) }
      let table = DataTable([DataTable.Column("Text"), DataTable.Column("Written as")],
                            aliases.map { [DataTable.Cell($0.0), DataTable.Cell($0.1)] }, selected: picked_alias)
      { [weak self] in
         self?.picked_alias = $0
         self?.refresh()
      }
      let picked = picked_alias.flatMap { aliases.indices.contains($0) ? aliases[$0].0 : nil }

      return .group("Aliases: texts written with other characters", .column(
         Node(.table(table)).with(key: Key.ALIASES, fills: true),
         .row(.button("Add...") { [weak self] in self?.add_alias(nil) }.with(enabled: is_own),
              .button("Remove")
              { [weak self] in
                 if let picked
                 {
                    self?.change("Remove alias") { try CodePageEdits.remove_alias($0, picked) }
                 }
              }.with(enabled: is_own && picked != nil)))).with(fills: true)
   }

   override func view() -> Node
   {
      let is_own = file != nil
      let can_change = is_own && code <= TextFormat.MAX_GLYPH_CODE
      let head = file.map { file in
         "Language \(JsonText.repr(page?.id ?? "")): \(Files.name(of: file.path))" + (file.dirty ? " *" : "")
      } ?? remark

      let page_side = Node.column(
         .row(.label(head, .heading).with(fills: true),
              is_own ? nil : .button("Give the game its own code page") { [weak self] in self?.give_own() }
                 .with(tip: "Copies the engine's page into data/text/ and names it in the project")),
         is_own ? nil : .label("Shown: the engine's own page.", .muted),
         grid(),
         .label(description(code)),
         .row(.text("Character", page?.characters[code] ?? "") { [weak self] in self?.set($0) }
                 .with(enabled: can_change, width: CodePagePanel.CHARACTER_WIDTH),
              .button("Unset") { [weak self] in self?.clear() }
                 .with(tip: "Leave the code without a character",
                       enabled: can_change && page?.characters[code] != nil)),
         font_problem.map { .label($0, .error) })

      return .split(is_horizontal: true, page_side.with(fills: true),
                    .split(is_horizontal: false, missing_list(is_own), alias_list(is_own))
                       .with(width: CodePagePanel.LISTS_WIDTH))
   }
}
