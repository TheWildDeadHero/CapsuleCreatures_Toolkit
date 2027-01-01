/// The credits: pages of a heading and names, shown as the credits sequence shows them.
final class CreditsPanel: AssetPanel
{
   enum Key
   {
      static let LIST = "credits pages"
      static let NAMES = "names"
      static let PREVIEW = "credits preview"
   }

   private static let LIST_WIDTH = 260.0
   private static let ZOOM = 2
   private static let NUMBER_FORMAT = "%02d"
   private static let TEXT_ENDINGS = ["txt"]
   private static let FILE_NAME = "credits.txt"
   private static let NEW_PAGE = CreditsEntry(heading: "HEADING", names: "Name")

   private var prefix = TextChecks.CREDITS
   private var picked = 0
   private let typed = TypedText()

   private var pages: [CreditsEntry] { TextChecks.credits(project, prefix) }

   override func finish_typing() { typed.finish() }

   private func set_prefix(_ text: String)
   {
      typed.finish()
      let upper = text.trimmed.uppercased()
      prefix = upper.isEmpty ? TextChecks.CREDITS : upper
      picked = 0
      refresh()
   }

   private func pick(_ row: Int)
   {
      typed.finish()
      picked = row
      refresh()
   }

   /// Stores other pages, unless they are the same.
   private func store(_ label: String, _ next: [CreditsEntry], picking row: Int? = nil)
   {
      if next != pages
      {
         change(label) { try TextChecks.set_credits(project, next, prefix) }
      }

      picked = row ?? picked
      refresh()
   }

   private func edit(_ row: Int, _ change: (inout CreditsEntry) -> Void)
   {
      var next = pages

      if next.indices.contains(row)
      {
         change(&next[row])
         store("Edit credits", next)
      }
   }

   private func type(_ names: String)
   {
      let row = picked
      typed.type(names, host) { [weak self] names in self?.edit(row) { $0.names = names } }
      refresh()
   }

   private func add()
   {
      typed.finish()
      var next = pages
      let at = min(next.isEmpty ? 0 : picked + 1, next.count)
      next.insert(CreditsPanel.NEW_PAGE, at: at)
      store("Add credits page", next, picking: at)
   }

   private func remove()
   {
      typed.drop()
      var next = pages

      if next.indices.contains(picked)
      {
         next.remove(at: picked)
         store("Remove credits page", next, picking: min(picked, max(0, next.count - 1)))
      }
   }

   private func move(by step: Int)
   {
      typed.finish()
      var next = pages

      if next.indices.contains(picked), next.indices.contains(picked + step)
      {
         next.swapAt(picked, picked + step)
         store("Move credits page", next, picking: picked + step)
      }
   }

   private func read_file()
   {
      typed.finish()

      if let path = host.open_file(FileQuestion("Import credits", CreditsPanel.TEXT_ENDINGS))
      {
         attempt("Import credits")
         {
            guard let text = String(bytes: try Files.read(path), encoding: .utf8) else
            {
               throw DocumentError("\(Files.name(of: path)) is no UTF-8 text")
            }

            let read = TextChecks.parse_credits(text)
            store("Import credits", read, picking: 0)
            say("\(read.count) pages imported")
         }
      }
   }

   private func write_file()
   {
      typed.finish()

      if let path = host.save_file(FileQuestion("Export credits", CreditsPanel.TEXT_ENDINGS,
                                                name: CreditsPanel.FILE_NAME))
      {
         attempt("Export credits")
         {
            try Files.write(path, Array(TextChecks.format_credits(pages).utf8))
            say("Wrote \(path)")
         }
      }
   }

   override func view() -> Node
   {
      let pages = pages
      picked = max(0, min(picked, pages.count - 1))
      let has = !pages.isEmpty
      let rows = pages.enumerated().map { index, page in
         ListEntry(String(index), String(format: CreditsPanel.NUMBER_FORMAT, index + 1) + "  " +
                                  (page.heading.isEmpty ? "(no heading)" : page.heading))
      }
      let list = EntryList(rows, selected: has ? String(picked) : nil) { [weak self] in self?.pick(Int($0) ?? 0) }

      let left = Node.column(
         .text("Key prefix", prefix) { [weak self] in self?.set_prefix($0) },
         Node(.list(list)).with(key: Key.LIST, fills: true),
         .row(.button("Add page") { [weak self] in self?.add() },
              .button("Remove") { [weak self] in self?.remove() }.with(enabled: has),
              .button("Up") { [weak self] in self?.move(by: -1) }.with(enabled: picked > 0),
              .button("Down") { [weak self] in self?.move(by: 1) }.with(enabled: picked + 1 < pages.count)),
         .row(.button("Import .txt...") { [weak self] in self?.read_file() }
                 .with(tip: "Pages separated by blank lines; first line of each is the heading"),
              .button("Export .txt...") { [weak self] in self?.write_file() }))

      return .split(is_horizontal: true, left.with(width: CreditsPanel.LIST_WIDTH),
                    (has ? form(pages[picked]) : .label("No pages. Add one or import a text file.")).with(fills: true))
   }

   private func form(_ page: CreditsEntry) -> Node
   {
      let names = typed.text ?? page.names
      let row = picked
      let headings = TextChecks.problems(page.heading, rows: 1, project.page).map { "heading: \($0)" }
      let problems = headings + TextChecks.problems(names, rows: TextChecks.NAMES_ROWS,
                                                    project.page).map { "names: \($0)" }

      let fields = Node.column([
         .text("Heading", page.heading) { [weak self] text in
            self?.typed.finish()
            self?.edit(row) { $0.heading = text }
         },
         Node(.code(CodeField(text: names, color: { _ in [] }) { [weak self] in self?.type($0) }))
            .with(key: Key.NAMES, fills: true)] +
         (problems.isEmpty ? ["Fits."] : problems).map {
            .label($0, $0.contains(TextChecks.ERROR) ? .error : .normal)
         } + [.label("Page n is the text pair numbered n; the credits sequence decides how many pages it shows.",
                     .muted)])

      do
      {
         var screen = ScreenText(project.page, try workspace.printed_font())
         screen.print_credits(page.heading, names)
         let picture = PixelPicture(screen.image, zoom: CreditsPanel.ZOOM)
         return .split(is_horizontal: true, fields.with(fills: true),
                       Node.scroll(Node(.picture(picture)).with(key: Key.PREVIEW))
                          .with(width: Double(ScreenText.WIDTH * CreditsPanel.ZOOM)))
      }
      catch
      {
         return .column(fields.with(fills: true), .label("No preview: \(words(for: error))", .error))
      }
   }
}
