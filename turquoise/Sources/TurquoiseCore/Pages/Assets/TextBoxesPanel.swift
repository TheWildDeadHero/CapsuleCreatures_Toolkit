import Foundation

/// The text box styles of the manifest: the window, its frame, colors and arrow, with a text typed in it as the engine
/// types it.
final class TextBoxesPanel: StylePanel
{
   enum Key
   {
      static let STYLES = "text box styles"
      static let COLORS = "window colors"
      static let FRAME_COLORS = "frame colors"
      static let ARROW = "arrow steps"
      static let PREVIEW = "text box preview"
   }

   private static let PREVIEW_WIDTH = PreviewPane.width(zoom: ZOOM)
   private static let ZOOM = 2
   private static let ARROW_ZOOM = 4
   private static let NO_FONT = "(none)"
   private static let NO_TABLE = "(none)"
   private static let NEW_KEY = "text_box:MESSAGE"
   private static let SAMPLE = "The quick brown fox\\njumps over the lazy dog."
   private static let IMAGE_ENDINGS = ["png"]
   private static let NEW_STEPS = [0]

   /// The text the preview types: a key of a table, or the words themselves.
   private var text = SAMPLE
   private var table_path: String?
   private var policy = KeyPolicy.advance
   private var control_number = 0

   /// The text as it was typed last, with what it was typed from.
   private var typed: (state: String, run: TextRun)?
   private lazy var bar = FrameBar { [weak self] _ in self?.refresh() }

   override var inner_panels: [Panel] { [bar] }

   override func leave() { bar.stop() }

   // -- styles -------------------------------------------------------------------------------------------------------

   private func add(like: String?)
   {
      let title = like == nil ? "New text box style" : "Copy text box style"
      let start = like.map { "\($0)_COPY" } ?? TextBoxesPanel.NEW_KEY

      guard let typed = ask(title, start: start), let new = try? TextBoxStyles.full_key(typed) else
      {
         return
      }

      let font = like == nil ? AssetTables.font_keys(project).first : nil

      if change(title, { try TextBoxStyles.add(project, new, font: font, like: like) })
      {
         pick(new)
      }
   }

   private func rename()
   {
      if let key, let typed = ask("Rename text box style", start: key), let new = try? TextBoxStyles.full_key(typed),
         edit("Rename text box style", { try TextBoxStyles.rename(project, $0, to: new) })
      {
         pick(new)
      }
   }

   private func remove()
   {
      if edit("Remove text box style", { try TextBoxStyles.remove(project, $0) })
      {
         pick(nil)
      }
   }

   private func move_old()
   {
      var moved: [TextBoxMigration.Moved] = []

      if change("Move text box styles", { moved = TextBoxMigration.run(project) })
      {
         let dropped = moved.filter { !$0.dropped.isEmpty }.map { "\($0.name): \($0.dropped.joined(separator: ", "))" }
         say("\(moved.count) styles are assets now" +
             (dropped.isEmpty ? "" : " (left out: \(dropped.joined(separator: "; ")))"))
         pick(moved.first?.key ?? key)
      }
   }

   private func list() -> Node
   {
      let old = TextBoxMigration.styles(project).count
      let list = EntryList(entries(AssetCompiler.Kind.TEXT_BOX), selected: key) { [weak self] in self?.pick($0) }
      let has = key != nil

      return .column(
         .label("Text box styles"),
         Node(.list(list)).with(key: Key.STYLES, fills: true),
         .row(.button("Add...") { [weak self] in self?.add(like: nil) },
              .button("Copy...") { [weak self] in self?.add(like: self?.key) }.with(enabled: has)),
         .row(.button("Rename...") { [weak self] in self?.rename() }.with(enabled: has),
              .button("Remove") { [weak self] in self?.remove() }.with(enabled: has)),
         old == 0 ? nil : .button("Move \(old) older styles here") { [weak self] in self?.move_old() }
            .with(tip: "Older studios kept text box styles where the engine doesn't read them"))
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   private func setting(_ field: TextBoxField, _ style: JsonObject) -> Node
   {
      let value = field.value(in: style)
      let key = "\(field.group.rawValue) \(field.key)"
      let set = { [weak self] (next: Int?) in
         if next != value, let self
         {
            self.edit(field.label) { try TextBoxStyles.set(self.project, $0, field, next) }
         }
      }

      if !field.words.isEmpty
      {
         return Node.choice(field.label, field.words, field.words[value ?? 0]) { set(field.words.firstIndex(of: $0)) }
            .with(key: key, tip: field.tip)
      }

      return field.is_optional
         ? StylePanel.optional_number(field.label, value, field.range, tip: field.tip, set).with(key: key)
         : Node.number(field.label, value ?? 0, field.range) { set($0) }.with(key: key, tip: field.tip)
   }

   private func settings(_ group: TextBoxField.Group, _ style: JsonObject) -> [Node]
   {
      return StylePanel.pairs(TextBoxField.ALL.filter { $0.group == group }.map { setting($0, style) })
   }

   private func fonts(_ style: JsonObject) -> Node
   {
      let fonts = AssetTables.font_keys(project)
      let used = style["font"].is_truthy ? style["font"].words : TextBoxesPanel.NO_FONT
      let named = fonts.contains(used) || used == TextBoxesPanel.NO_FONT ? fonts : fonts + [used]
      let controls = TextBoxStyles.control_fonts(style)
      let set = { [weak self] (number: Int, font: String?) in
         _ = self.map { panel in
            panel.edit("Font of a control") { try TextBoxStyles.set_control_font(panel.project, $0, number, font) }
         }
      }

      let rows = controls.map { number, font in
         Node.row(.choice("Font \(number)", fonts.contains(font) ? fonts : fonts + [font], font) { set(number, $0) },
                  .button("Remove") { set(number, nil) }.with(key: "remove font \(number)"))
      }
      let add = Node.row(
         .number("Number", control_number, 0...TextBoxRules.MAX_FONTS - 1) { [weak self] in self?.control_number = $0 },
         .button("Add font") { [weak self] in set(self?.control_number ?? 0,
                                                  fonts.first) }.with(enabled: !fonts.isEmpty))

      return .column(
         .choice("Font", [TextBoxesPanel.NO_FONT] + named, used) { [weak self] font in
            guard let self, font != used else
            {
               return
            }

            self.edit("Font") {
               try TextBoxStyles.set_font(self.project, $0, font == TextBoxesPanel.NO_FONT ? nil : font)
            }
         },
         .group("Fonts for {font:number} in texts", .column(rows + [add])))
   }

   // -- colors -------------------------------------------------------------------------------------------------------

   private func pick_color(_ entry: Int, _ style: JsonObject, _ group: TextBoxField.Group)
   {
      let picture = TextBoxPicture(style, project.source)
      var colors = (group == .window ? picture.pens : picture.frame_pens).colors
      let is_stored = TextBoxStyles.palette(style, group) != nil

      // The first color of a bank is the backdrop's, which a palette doesn't store.
      guard entry > 0 || group == .window, is_stored || group == .window,
            let color = host.ask_color("Color \(entry)", start: colors[entry]) else
      {
         return
      }

      colors[entry] = color
      edit("Color")
      {
         if is_stored, entry > 0
         {
            try TextBoxStyles.set_palette(project, $0, group, Array(colors.dropFirst()))
         }
         else
         {
            try TextBoxStyles.set_preview_colors(project, $0, colors)
         }
      }
   }

   private func store(_ is_stored: Bool, _ style: JsonObject, _ group: TextBoxField.Group)
   {
      let colors = Array(TextBoxPicture(style, project.source).pens.colors.dropFirst())
      edit("Palette") { try TextBoxStyles.set_palette(project, $0, group, is_stored ? colors : nil) }
   }

   private func colors(_ style: JsonObject) -> Node
   {
      let picture = TextBoxPicture(style, project.source)

      return .column(
         .group("Window colors", .column(
            PaletteStrip.node(picture.pens.colors) { [weak self] in self?.pick_color($0, style, .window) }
               .with(key: Key.COLORS, tip: "Click a color to change it; the first is the backdrop"),
            Node.check("The game loads these colors", TextBoxStyles.palette(style, .window) != nil) { [weak self] in
               self?.store($0, style, .window)
            }.with(tip: "Stored in the style; else only the preview uses them"))),
         .group("Frame colors", .column(
            PaletteStrip.node(picture.frame_pens.colors) { [weak self] in self?.pick_color($0, style, .frame) }
               .with(key: Key.FRAME_COLORS),
            .check("The frame has its own colors", TextBoxStyles.palette(style, .frame) != nil) { [weak self] in
               self?.store($0, style, .frame)
            })))
   }

   // -- pictures -----------------------------------------------------------------------------------------------------

   /// Asks for a picture and gives its path from the manifest's folder.
   private func choose_image(_ then: (String) -> Void)
   {
      if let path = host.open_file(FileQuestion("Choose a picture", TextBoxesPanel.IMAGE_ENDINGS,
                                                folder: project.folder))
      {
         then(Files.relative(path, to: project.folder))
      }
   }

   private func set_frame_image(_ path: String)
   {
      edit("Frame picture") { try TextBoxStyles.set_frame_image(project, $0, path.trimmed.isEmpty ? nil : path) }
   }

   private func frame(_ style: JsonObject) -> [Node]
   {
      let lines = TextBoxStyles.frame_entries(style)
      let most = 0...TextPens.DEFAULT_COLORS.count - 1
      let set = { [weak self] (outer: Int, inner: Int) in
         _ = self.map { panel in
            panel.edit("Frame lines") { try TextBoxStyles.set_frame_entries(panel.project, $0, outer: outer,
                                                                            inner: inner) }
         }
      }

      return [
         .row(.text("Frame picture", TextBoxStyles.frame_image(style) ?? "", placeholder: "(drawn: two lines)")
              { [weak self] in
                 self?.set_frame_image($0)
              }.with(tip: "A palette PNG of 24 by 24 pixels with the frame's nine tiles", fills: true),
              .button("Choose...") { [weak self] in self?.choose_image { self?.set_frame_image($0) } }
                 .with(key: "choose frame picture")),
         .row(.number("Outer line", lines[0],
                      most) { set($0, lines[1]) }.with(tip: "The color of a drawn frame's lines"),
              .number("Inner line", lines[1], most) { set(lines[0], $0) })]
   }

   private func set_arrow(_ style: JsonObject, image: String? = nil, height: Int?? = nil, steps: [Int]? = nil,
                          delay: Int? = nil)
   {
      let old = TextBoxStyles.arrow_image(style)
      let image = image ?? old?.text("image") ?? ""

      guard !image.trimmed.isEmpty else
      {
         edit("Arrow picture") { try TextBoxStyles.remove_arrow(project, $0) }
         return
      }

      let steps = steps ?? old?.array("steps")?.integers ?? TextBoxesPanel.NEW_STEPS
      edit("Arrow picture")
      {
         try TextBoxStyles.set_arrow(project, $0, image, height: height ?? old?.integer("height"),
                                     steps: steps.isEmpty ? TextBoxesPanel.NEW_STEPS : steps,
                                     delay: delay ?? old?.integer("delay") ?? 0)
      }
   }

   private func set_steps(_ style: JsonObject, _ text: String)
   {
      let steps = text.split { $0 == "," || $0.isWhitespace }.map { Int($0) }

      if steps.contains(nil)
      {
         say("The steps are rows of the picture, such as 0, 1, 2, 1")
         refresh()
      }
      else
      {
         set_arrow(style, steps: steps.compactMap { $0 })
      }
   }

   private func arrow(_ style: JsonObject) -> Node
   {
      let arrow = TextBoxStyles.arrow_image(style)
      let has = arrow != nil
      let steps = (arrow?.array("steps")?.integers ?? []).map(String.init).joined(separator: ", ")
      let most = TextBoxRules.MAX_ARROW_ROWS

      return .group("Waiting arrow", .column(
         .row(.text("Arrow picture", arrow?.text("image") ?? "", placeholder: "(none: the waiting glyph blinks)")
              { [weak self] in
                 self?.set_arrow(style, image: $0)
              }.with(tip: "A palette PNG 8 pixels wide; its colors are the window's, the first shows the background",
                     fills: true),
              .button("Choose...") { [weak self] in self?.choose_image { self?.set_arrow(style, image: $0) } }
                 .with(key: "choose arrow picture")),
         .row(StylePanel.optional_number("Rows shown", arrow?.integer("height"), 1...most,
                                         tip: "Rows shown at once; else the whole picture") { [weak self] in
                 self?.set_arrow(style, height: .some($0))
              }.with(enabled: has),
              .number("Frames per step", arrow?.integer("delay") ?? 0, 0...most) { [weak self] in
                 self?.set_arrow(style, delay: $0)
              }.with(enabled: has)),
         .text("Steps", steps, placeholder: "0") { [weak self] in self?.set_steps(style, $0) }
            .with(tip: "The first row shown in each step, such as 0, 1, 2, 1", enabled: has),
         TextBoxPicture(style, project.source).arrow_strip.map {
            Node(.picture(PixelPicture($0, zoom: TextBoxesPanel.ARROW_ZOOM))).with(key: Key.ARROW)
         }))
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   /// The preview's text typed in a style; typed again only when something it depends on changed.
   private func run(_ style: JsonObject, _ font: CompiledFont) throws -> TextRun
   {
      let codes = try workspace.settings.encode(workspace.text(text) { $0.path == table_path }, "preview")
      let fonts = workspace.fonts.values.map { "\($0.path) \($0.revision)" }.sorted()
      let state = "\(JsonText.format_flat(.object(style))) \(codes) \(policy) \(fonts)"

      if let typed, typed.state == state
      {
         return typed.run
      }

      let controls = TextBoxStyles.control_fonts(style).compactMap { number, key in
         workspace.compiled_font(key).map { (number, $0) }
      }
      let run = TextRun(codes, TextBoxStyles.settings(style, project.source), font, policy,
                        fonts: Dictionary(controls, uniquingKeysWith: { $1 }),
                        placeholders: workspace.settings.stand_ins(), workspace.window_rules)
      typed = (state, run)
      bar.set_range(0...run.frames.count - 1, showing: run.stops[0])
      return run
   }

   private func preview(_ style: JsonObject, _ font: CompiledFont?) -> Node
   {
      let picture = TextBoxPicture(style, project.source)
      let tables = AssetTables.table_set(project)
      let table = tables.first { $0.path == table_path }.flatMap { try? workspace.table($0.path) }
      let texts = table.map { TextTableEdits.rows($0).map(\.key) } ?? []
      let policies = KeyPolicy.allCases

      let choices: [Node] = [
         .text("Text", text, names: [TextBoxesPanel.SAMPLE] + texts) { [weak self] in
            self?.text = $0
            self?.refresh()
         }.with(tip: "A text's key, or words of your own with \\n for a new line"),
         .choice("Buttons", policies.map(\.label), policy.label) { [weak self] name in
            self?.policy = policies.first { $0.label == name } ?? .advance
            self?.refresh()
         }]

      var shown: [Node] = [.label("There is nothing to type: a font and a text are needed.", .muted)]
      var image = picture.screen(nil)

      if let font
      {
         do
         {
            let run = try run(style, font)
            image = picture.screen(run.frames[min(bar.frame, run.frames.count - 1)], width: run.w)
            let stop = (run.stops.lastIndex { $0 <= bar.frame } ?? 0) + 1
            shown = [.number("Wait", stop, 1...run.stops.count) { [weak self] in self?.bar.show(run.stops[$0 - 1]) }
                        .with(tip: "Goes to where the text waits for a button, or ends"),
                     Node(.embedded(bar)).with(key: "frames"), .label(run.summary, .muted)]
         }
         catch
         {
            shown = [.label("No preview: \(words(for: error))", .error)]
         }
      }

      return .column(choices + shown +
         [.scroll(Node(.picture(PixelPicture(image, zoom: TextBoxesPanel.ZOOM))).with(key: Key.PREVIEW))
            .with(fills: true),
          apply(style, tables)])
   }

   private func apply(_ style: JsonObject, _ tables: [TableReference]) -> Node
   {
      let names = [TextBoxesPanel.NO_TABLE] + tables.map(\.label)
      let chosen = tables.first { $0.path == table_path }

      return .row(
         .choice("Text table", names, chosen?.label ?? TextBoxesPanel.NO_TABLE) { [weak self] name in
            self?.table_path = tables.first { $0.label == name }?.path
            self?.refresh()
         }.with(tip: "The table whose texts the preview offers"),
         .button("Give it this box") { [weak self] in chosen.map { self?.give_box(style, to: $0.path) } }
            .with(tip: "The table's box gets this style's width, without the margin, and its lines",
                  enabled: chosen != nil))
   }

   private func give_box(_ style: JsonObject, to path: String)
   {
      let box = TextBoxStyles.fit_box(style)

      attempt("Give a table this box")
      {
         let table = try workspace.table(path)
         let font = TextTableEdits.box(table).text("font")
         try table.edit("Box from a style") { try TextTableEdits.set_box(table, font: font, width: box.width,
                                                                         lines: box.lines) }
         say("Texts of \(Files.name(of: path)) are checked against \(box.width) pixels and \(box.lines) lines now")
      }
      on_edit()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      key = AssetPanel.kept(key, in: keys)

      guard let style else
      {
         return .split(is_horizontal: true, list().with(width: StylePanel.LIST_WIDTH),
                       Node.label("There are no text box styles yet. Add one.", .muted).with(fills: true))
      }

      let font = workspace.compiled_font(style["font"].words)
      let size = CellArea(0, 0, TextBoxStyles.number(style, "width"), TextBoxStyles.number(style, "height"))
      let tiles = max(0, size.w * size.h)
      let form = Node.column(
         checks(style, font, keys: AssetTables.font_keys(project), fine: "The engine draws this box as shown.") +
         [.label("The game gives the window \(tiles) tiles, \(tiles * TextWindowRules.TILE_BYTES) bytes.", .muted),
          fonts(style),
          .group("Window", .column(settings(.window, style))),
          colors(style),
          .group("Frame", .column(settings(.frame, style) + frame(style))),
          arrow(style)])

      return .split(is_horizontal: true, list().with(width: StylePanel.LIST_WIDTH), .scroll(form).with(fills: true),
                    preview(style, font).with(width: TextBoxesPanel.PREVIEW_WIDTH))
   }
}
