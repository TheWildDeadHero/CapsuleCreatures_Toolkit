/// The text tables an asset manifest reaches: their texts, checked against their box, and beside other languages.
final class TextTablesPanel: AssetPanel
{
   enum Key
   {
      static let TEXTS = "table texts"
      static let TEXT = "table text"
      static let LINES = "fitted lines"
      static let LANGUAGES = "languages"
      static let PREVIEW = "table text preview"
   }

   private static let LIST_WIDTH = 260.0
   private static let PREVIEW_WIDTH = PreviewPane.width(zoom: ZOOM)
   private static let NUMBER_WIDTH = 60.0
   private static let KEY_WIDTH = 220.0
   private static let ZOOM = 2

   /// Pixels around a text shown without a text box style.
   private static let MARGIN = 4
   private static let MOST = 1024
   private static let BOX_FONT = "(the box's)"
   private static let NO_FONT = "(none)"
   private static let NO_STYLE = "(only the box)"
   private static let EVERY_LANGUAGE = "(every language)"
   private static let NEW_KEY = "text:NEW"

   private var path: String?
   private var key: String?
   private var filter = ""
   private var missing_only = false

   /// The text box style the preview uses; nil: none was chosen, so the first is taken.
   private var style: String?
   private var stop = 0
   private var insertion: CodeField.Insertion?
   private let typed = TypedText()

   /// The whole table's fit, with the state of the documents it was made for: large tables take a while.
   private var fit: (state: [String], fit: TableFit)?

   // -- documents ----------------------------------------------------------------------------------------------------

   private var tables: [TableReference] { AssetTables.table_set(project) }

   /// The table shown, or nil.
   private var table: Document? { path.flatMap { try? workspace.table($0) } }

   override var document: Document { table ?? project.document }

   override func finish_typing() { typed.finish() }

   private func edit(_ label: String, _ work: (Document) throws -> Void) -> Bool
   {
      return table.map { table in change(label, in: table) { try work(table) } } ?? false
   }

   private func table_fit(_ table: Document) -> TableFit
   {
      let state = ([table] + workspace.fonts.values.sorted { $0.path < $1.path }).map { "\($0.path) \($0.revision)" }

      if let fit, fit.state == state
      {
         return fit.fit
      }

      let made = TableFit(table, workspace.settings)
      fit = (state, made)
      return made
   }

   // -- choosing -----------------------------------------------------------------------------------------------------

   private func pick_table(_ next: String)
   {
      typed.finish()
      (path, key, stop) = (next, nil, 0)
      refresh()
   }

   private func pick(_ next: String?)
   {
      typed.finish()
      (key, stop) = (next, 0)
      refresh()
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private func type(_ text: String, _ key: String)
   {
      typed.type(text, host)
      { [weak self] text in
         guard let table = self?.table, let row = try? TextTableEdits.entry(table, key), row.text != text else
         {
            return
         }

         _ = self?.edit("Edit text") { try TextTableEdits.set_text($0, key, text) }
      }
      refresh()
   }

   private func insert(_ markup: String)
   {
      insertion = CodeField.Insertion(number: (insertion?.number ?? 0) + 1, text: markup)
      refresh()
   }

   /// The keys of the other tables that a build takes together with this one.
   private func other_keys() -> Set<String>
   {
      let own = table?.data.text(AssetTables.LANGUAGE) ?? ""
      let others = tables.filter {
         $0.path != path && $0.is_listed && (own.isEmpty || $0.language.isEmpty || $0.language == own)
      }
      return Set(others.compactMap { try? workspace.table($0.path) }.flatMap(TextTableEdits.rows).map(\.key))
   }

   private func add()
   {
      typed.finish()
      let others = other_keys()

      if let new = ask("New text", start: TextTablesPanel.NEW_KEY),
         edit("New text", { try TextTableEdits.add_text($0, new, keys: others) })
      {
         pick(new)
      }
   }

   private func rename(_ key: String)
   {
      typed.finish()
      let others = other_keys()

      if let new = ask("Rename text", start: key), new != key,
         edit("Rename text", { try TextTableEdits.rename_text($0, key, to: new, keys: others) })
      {
         pick(new)
      }
   }

   private func remove(_ key: String)
   {
      typed.drop()

      if edit("Remove text", { try TextTableEdits.remove_text($0, key) })
      {
         pick(nil)
      }
   }

   private func set_box(_ box: JsonObject, font: String?? = nil, width: Int? = nil, lines: Int? = nil)
   {
      let (width, lines) = (width ?? box.integer("width") ?? 0, lines ?? box.integer("lines") ?? 0)
      let font = font ?? box.text("font")
      _ = edit("Box") {
         try TextTableEdits.set_box($0, font: font, width: width > 0 ? width : nil, lines: lines > 0 ? lines : nil)
      }
   }

   private func set_language(_ name: String)
   {
      let name = name.trimmed
      let language = name.isEmpty || name == TextTablesPanel.EVERY_LANGUAGE ? nil : name

      if table?.data.text(AssetTables.LANGUAGE) != language
      {
         _ = edit("Table language") { try TextTableEdits.set_language($0, language) }
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let tables = tables
      path = AssetPanel.kept(path, in: tables.map(\.path))

      guard let path else
      {
         return .label("The manifest lists no text tables; add one on the Manifest tab to edit it here.", .muted)
      }

      let names = tables.map { $0.language.isEmpty ? $0.label : "\($0.label) [\($0.language)]" }
      let choice = Node.choice("Table", names, tables.firstIndex { $0.path == path }.map { names[$0] })
      { [weak self] name in
         names.firstIndex(of: name).map { self?.pick_table(tables[$0].path) }
      }

      do
      {
         let table = try workspace.table(path)
         let list = list(table)
         return .split(is_horizontal: true, .column([choice] + list).with(width: TextTablesPanel.LIST_WIDTH),
                       .split(is_horizontal: false, editor(table).with(fills: true),
                              languages(table, tables).with(fills: true)).with(fills: true),
                       preview(table).with(width: TextTablesPanel.PREVIEW_WIDTH))
      }
      catch
      {
         return .column(choice, .label(words(for: error), .error))
      }
   }

   private func list(_ table: Document) -> [Node]
   {
      let wanted = filter.trimmed.lowercased()
      let rows = TextTableEdits.rows(table).filter {
         wanted.isEmpty || $0.key.lowercased().contains(wanted) || $0.text.lowercased().contains(wanted)
      }
      let bad = Set(table_fit(table).problems.map(\.key))
      key = AssetPanel.kept(key, in: rows.map(\.key))
      let entries = rows.map { ListEntry($0.key, $0.key, style: bad.contains($0.key) ? .error : .normal) }

      return [
         .text("", filter, placeholder: "Filter keys and texts") { [weak self] in
            self?.filter = $0
            self?.pick(self?.key)
         }.with(key: "Filter"),
         Node(.list(EntryList(entries, selected: key) { [weak self] in self?.pick($0) }))
            .with(key: Key.TEXTS, fills: true),
         .row(.button("Add...") { [weak self] in self?.add() },
              .button("Rename...") { [weak self] in self?.key.map { self?.rename($0) } }.with(enabled: key != nil),
              .button("Remove") { [weak self] in self?.key.map { self?.remove($0) } }.with(enabled: key != nil))]
   }

   /// The text shown, as it is typed.
   private func row(_ table: Document) -> TextRow?
   {
      return key.flatMap { try? TextTableEdits.entry(table, $0) }.map {
         TextRow(key: $0.key, text: typed.text ?? $0.text, wrap: $0.wrap, font: $0.font)
      }
   }

   private func editor(_ table: Document) -> Node
   {
      guard let row = row(table) else
      {
         return .column(.label("The table has no texts yet.").with(fills: true), box(table))
      }

      let (settings, engine) = (workspace.settings, project.engine)
      let fonts = [TextTablesPanel.BOX_FONT] + TextTableEdits.fonts(table)
      var field = CodeField(text: row.text, color: TextMarkup.colors(settings, engine))
      { [weak self] in
         self?.type($0, row.key)
      }
      field.insertion = insertion

      let bar = Node.row(
         .choice("Line breaks", TableTexts.WRAPS, row.wrap) { [weak self] wrap in
            self?.typed.finish()
            _ = self?.edit("Line breaks") { try TextTableEdits.set_wrap($0, row.key, wrap) }
         }.with(tip: "Original: the text's own breaks stay, and each line has to fit. Auto: broken at spaces to fit " +
                     "the " +
                     "box, with a new page after its lines."),
         .choice("Font", fonts, row.font ?? TextTablesPanel.BOX_FONT) { [weak self] font in
            self?.typed.finish()
            _ = self?.edit("Font") {
               try TextTableEdits.set_text_font($0, row.key, font == TextTablesPanel.BOX_FONT ? nil : font)
            }
         },
         Node(.menu_button("Insert", TextMarkup.menu(settings, engine) { [weak self] in self?.insert($0) }))
            .with(tip: "Put a control, a placeholder, a term or a named glyph in at the cursor"))

      let fit = TextFit(row, of: table, settings)
      let lines = fit.lines.map { line -> [DataTable.Cell] in
         let style: TextStyle = line.is_over ? .error : line.is_unsure ? .warning : .normal
         return [DataTable.Cell(String(line.number), style), DataTable.Cell("\(line.width)/\(line.box)", style),
                 DataTable.Cell(line.text, style)]
      }
      let columns = [DataTable.Column("Line", width: TextTablesPanel.NUMBER_WIDTH),
                     DataTable.Column("Pixels", width: TextTablesPanel.NUMBER_WIDTH), DataTable.Column("Text")]

      return .column(bar, Node(.code(field)).with(key: Key.TEXT, fills: true), verdict(fit),
                     Node(.table(DataTable(columns, lines))).with(key: Key.LINES, fills: true), box(table))
   }

   private func verdict(_ fit: TextFit) -> Node
   {
      if let error = fit.error
      {
         return .label("Does not compile: \(error)", .error)
      }

      if let worst = fit.over.max(by: { $0.width < $1.width })
      {
         return .label("\(fit.over.count) lines are wider than the box (\(fit.box_width) pixels): line " +
                       "\(worst.number) has \(worst.width).", .error)
      }

      if fit.lines.contains(where: \.is_unsure)
      {
         return .label("Fits the box, but a placeholder isn't counted: the game's text may be longer.", .warning)
      }

      return .label(!fit.lines.isEmpty ? "Fits the box."
                    : fit.box_width > 0 ? "Broken at spaces to fit the box." : "There is no box to fit.")
   }

   private func box(_ table: Document) -> Node
   {
      let box = TextTableEdits.box(table)
      let fonts = [TextTablesPanel.NO_FONT] + TextTableEdits.fonts(table)
      let fit = table_fit(table)
      let most = 0...TextTablesPanel.MOST
      let summary = "\(fit.checked) texts checked against the box: \(fit.over) lines wider (\(fit.with_placeholders) " +
                    "lines with placeholders measured without them), \(fit.problems.count) texts with problems"

      return .column(
         .row(.choice("Box font", fonts, box.text("font") ?? TextTablesPanel.NO_FONT) { [weak self] font in
                 self?.set_box(box, font: .some(font == TextTablesPanel.NO_FONT ? nil : font))
              },
              .number("Box width", box.integer("width") ?? 0, most) { [weak self] in self?.set_box(box, width: $0) }
                 .with(tip: "Pixels a line may take; 0: nothing is measured"),
              .number("Box lines", box.integer("lines") ?? 0, most) { [weak self] in self?.set_box(box, lines: $0) }),
         .label(summary, .muted))
   }

   // -- languages ----------------------------------------------------------------------------------------------------

   private func languages(_ table: Document, _ tables: [TableReference]) -> Node
   {
      // Other tables matter only when there is more than one language.
      let several = Set(tables.map(\.language)).subtracting([""]).count > 1
      let open = several ? tables.compactMap { try? workspace.table($0.path) } : [table]
      let shown = TableLanguages(table, among: open, project, open: workspace.open_tables, missing_only: missing_only)
      let own = table.data.text(AssetTables.LANGUAGE) ?? TextTablesPanel.EVERY_LANGUAGE
      let known = [TextTablesPanel.EVERY_LANGUAGE] + AssetTables.languages(project, open: workspace.open_tables)
      let columns = [DataTable.Column("Key", width: TextTablesPanel.KEY_WIDTH)] + shown.languages.map {
         DataTable.Column($0 == shown.build ? "\($0) (build)" : $0)
      }
      let rows = shown.rows.map { row in
         [DataTable.Cell(row.key)] + row.entries.map {
            DataTable.Cell($0.text, $0.source == .own ? .normal : $0.source == .fallback ? .muted : .error)
         }
      }
      let grid = DataTable(columns, rows, selected: shown.rows.firstIndex { $0.key == key }) { [weak self] row in
         self?.filter = ""
         self?.pick(shown.rows[row].key)
      }

      return .group("Languages", .column([
         .row(.text("This table's language", own, names: known) { [weak self] in self?.set_language($0) },
              .check("Only what is missing", missing_only) { [weak self] in
                 self?.missing_only = $0
                 self?.refresh()
              }),
         Node(.table(grid)).with(key: Key.LANGUAGES, fills: true)] +
         (shown.problem.map { [.label($0, .error)] } ?? []) + shown.notes.map { .label($0, .muted) }))
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   private func preview(_ table: Document) -> Node
   {
      let styles = project.keys(AssetCompiler.Kind.TEXT_BOX)
      let chosen = style.flatMap { ([TextTablesPanel.NO_STYLE] + styles).contains($0) ? $0 : nil } ?? styles.first
      let choice = Node.choice("Text box style", [TextTablesPanel.NO_STYLE] + styles,
                               chosen ?? TextTablesPanel.NO_STYLE)
      { [weak self] in
         self?.style = $0
         self?.stop = 0
         self?.refresh()
      }

      guard let row = row(table) else
      {
         return .column(choice)
      }

      let fit = TextFit(row, of: table, workspace.settings)

      guard fit.error == nil, let path = fit.font, let font = try? workspace.settings.font(path) else
      {
         return .column(choice, .label("No preview without a font and a text that compiles.", .muted))
      }

      let (count, image) = picture(table, fit, font, try? chosen.map { try TextBoxStyles.find(project, $0) })
      return .column(
         choice,
         .number("Wait", stop + 1, 1...count) { [weak self] in
            self?.stop = $0 - 1
            self?.refresh()
         }.with(tip: "\(count) times the text waits for a button, or ends"),
         .scroll(Node(.picture(PixelPicture(image, zoom: TextTablesPanel.ZOOM))).with(key: Key.PREVIEW))
            .with(fills: true))
   }

   /// The text where it waits, and how often it does.
   private func picture(_ table: Document, _ fit: TextFit, _ font: CompiledFont,
                        _ style: JsonObject?) -> (count: Int, image: PixelImage)
   {
      let placeholders = workspace.settings.stand_ins()

      if let style
      {
         let run = TextRun(fit.codes, TextBoxStyles.settings(style, project.source), font, .advance,
                           placeholders: placeholders, workspace.window_rules)
         stop = min(stop, run.stops.count - 1)
         return (run.stops.count, TextBoxPicture(style, project.source).screen(run.frames[run.stops[stop]],
                                                                               width: run.w))
      }

      let lines = max(1, TextTableEdits.box(table).integer("lines") ?? 1)
      let screens = TextScreens(fit.codes, lines: lines, placeholders: placeholders).screens
      stop = min(stop, screens.count - 1)
      let (margin, pens) = (TextTablesPanel.MARGIN, TextPens.PREVIEW)
      var image = PixelImage(w: max(1, fit.box_width) + margin + margin, h: lines * font.line_height + margin + margin,
                             fill: pens.color(pens.background))
      TextPicture.draw(font, screens[stop], margin, margin, pens, on: &image)
      return (screens.count, image)
   }
}
