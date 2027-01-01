/// The single texts of an asset manifest, checked against the code page and the width of the screen, with a preview.
final class TextsPanel: AssetPanel
{
   enum Key
   {
      static let LIST = "texts"
      static let TEXT = "text"
      static let PREVIEW = "text preview"
   }

   /// Where the preview shows a text.
   private enum Place: String, CaseIterable
   {
      case box = "Text box (cutscene)", left = "Layer, left", center = "Layer, centred"

      /// Columns that fit.
      var columns: Int
      {
         switch self
         {
            case .box: return BOX_COLUMNS
            case .left: return TextChecks.SCREEN_COLUMNS - 1
            case .center: return TextChecks.SCREEN_COLUMNS
         }
      }
   }

   private static let BOX_COLUMNS = 27

   /// The middle of the screen: the column and row a centered text starts from.
   private static let CENTER = Cell(15, 8)
   private static let LIST_WIDTH = 220.0
   private static let ZOOM = 2
   private static let NEW_KEY = "text:NEW TEXT"
   private static let TEXT = AssetCompiler.Kind.TEXT

   private var key: String?
   private var place = Place.box
   private let typed = TypedText()

   /// The texts of this tab; credits have their own.
   private var keys: [String] { project.keys(TextsPanel.TEXT).filter { !TextChecks.is_credits($0) } }

   override func finish_typing() { typed.finish() }

   private func pick(_ next: String?)
   {
      typed.finish()
      key = next
      refresh()
   }

   private func type(_ text: String, _ key: String)
   {
      typed.type(text, host)
      { [weak self] text in
         if let self, self.project.find(key) != nil, self.project.find(key)?.text("text") != text
         {
            self.change("Edit text") { try TextChecks.set_text(self.project, key, text) }
         }
      }
      refresh()
   }

   private func add()
   {
      typed.finish()

      if let new = ask("New text", start: TextsPanel.NEW_KEY)
      {
         let is_done = change("New text")
         {
            try project.add(JsonObject([("key", .string(new)), ("kind", .string(TextsPanel.TEXT)), ("text", "")]))
         }
         pick(is_done ? new : key)
      }
   }

   private func rename()
   {
      typed.finish()

      if let key, let new = ask("Rename text", start: key), new != key
      {
         let is_done = change("Rename text") { try project.rename(key, to: new) }
         pick(is_done ? new : key)
      }
   }

   private func delete()
   {
      typed.drop()

      if let key, change("Delete text", { try project.remove(key) })
      {
         pick(nil)
      }
   }

   /// Marks the characters the code page lacks.
   private static func colors(_ page: CodePage) -> (String) -> [CodeField.Span]
   {
      return { text in
         let missing = Set(text.components(separatedBy: "\n").flatMap(page.pieces)
            .filter { $0.codes == nil }.map(\.text))
         var place = 0
         var spans: [CodeField.Span] = []

         for character in text
         {
            let length = String(character).utf16.count
            spans += missing.contains(String(character).precomposedStringWithCanonicalMapping)
               ? [CodeField.Span(place, length, .problem)] : []
            place += length
         }

         return spans
      }
   }

   private func picture(_ text: String) throws -> PixelImage
   {
      var screen = ScreenText(project.page, try workspace.printed_font())

      switch place
      {
         case .box: screen.print_in_box(text)
         case .left: screen.print(text, 1, 1)
         case .center: screen.print(text, TextsPanel.CENTER.x, TextsPanel.CENTER.y, .center)
      }

      return screen.image
   }

   override func view() -> Node
   {
      let keys = keys
      key = AssetPanel.kept(key, in: keys)
      let list = EntryList(entries(TextsPanel.TEXT).filter { keys.contains($0.id) }, selected: key)
      { [weak self] in
         self?.pick($0)
      }

      let has = key != nil
      let left = Node.column(
         .label("Texts"),
         Node(.list(list)).with(key: Key.LIST, fills: true),
         .row(.button("New...") { [weak self] in self?.add() },
              .button("Rename...") { [weak self] in self?.rename() }.with(enabled: has),
              .button("Delete") { [weak self] in self?.delete() }.with(enabled: has)))

      guard let key else
      {
         return .split(is_horizontal: true, left.with(width: TextsPanel.LIST_WIDTH),
                       Node.label("The manifest has no texts of its own yet.", .muted).with(fills: true))
      }

      let text = typed.text ?? project.find(key)?.text("text") ?? ""
      var field = CodeField(text: text, color: TextsPanel.colors(project.page)) { [weak self] in self?.type($0, key) }
      field.placeholder = "The text"
      let problems = TextChecks.problems(text, columns: place.columns, project.page)
      let middle = Node.column([Node(.code(field)).with(key: Key.TEXT, fills: true)] +
         (problems.isEmpty ? ["Fits."]
          : problems).map { .label($0, $0.hasPrefix(TextChecks.ERROR) ? .error : .normal) })

      return .split(is_horizontal: true, left.with(width: TextsPanel.LIST_WIDTH), middle.with(fills: true),
                    preview(text).with(width: Double(ScreenText.WIDTH * TextsPanel.ZOOM)))
   }

   private func preview(_ text: String) -> Node
   {
      let choice = Node.choice("Shown in", Place.allCases.map(\.rawValue), place.rawValue)
      { [weak self] in
         self?.place = Place(rawValue: $0) ?? .box
         self?.refresh()
      }

      do
      {
         let shown = PixelPicture(try picture(text), zoom: TextsPanel.ZOOM)
         return .column(choice, .scroll(Node(.picture(shown)).with(key: Key.PREVIEW)).with(fills: true))
      }
      catch
      {
         return .column(choice, .label("No preview: \(words(for: error))", .error))
      }
   }
}
