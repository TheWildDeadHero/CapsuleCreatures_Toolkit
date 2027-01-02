import Foundation

/// The menus of text box styles: how one looks and answers to keys, with a preview that runs it as the engine does.
final class MenusPanel: StylePanel
{
   enum Key
   {
      static let STYLES = "menu styles"
      static let OPTIONS = "menu options"
      static let PREVIEW = "menu preview"
   }

   private static let PREVIEW_WIDTH = PreviewPane.width(zoom: ZOOM)
   private static let OPTIONS_HEIGHT = 110.0
   private static let ZOOM = 2
   private static let MOST = 255
   private static let KEYS_IN_ROW = 6

   /// What the buttons add to the preview's keys.
   private static let KEY_BUTTONS = [("Up", "up"), ("Down", "down"), ("Left", "left"), ("Right", "right"), ("A", "a"),
                                     ("B", "b"), ("Start", "start"), ("Hold Down", "down*60")]

   private let typed = TypedText()

   /// The options as they were typed: an empty line at the end is kept in the field, though it is no option.
   private var options_text = ""

   /// The menu as it ran last, with what it ran from.
   private var ran: (state: String, run: MenuRun)?
   private lazy var bar = FrameBar { [weak self] _ in self?.refresh() }

   override var inner_panels: [Panel] { [bar] }

   override func finish_typing() { typed.finish() }

   override func leave()
   {
      typed.finish()
      bar.stop()
   }

   override func pick(_ next: String?)
   {
      typed.finish()
      super.pick(next)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private func set_menu(_ has: Bool)
   {
      typed.finish()
      edit(has ? "Give menu" : "Remove menu") { try MenuStyles.set_menu(project, $0, has) }
   }

   private func set(_ field: MenuField, _ value: Json)
   {
      typed.finish()

      if let style, field.value(in: style) != value
      {
         edit(field.label) { try MenuStyles.set(project, $0, field, value) }
      }
   }

   private func set(_ setting: MenuPreview.Setting, _ value: Json)
   {
      typed.finish()
      edit("Menu preview") { try MenuPreview.set(project, $0, setting, value) }
   }

   private static func options(in text: String) -> [String]
   {
      let lines = text.components(separatedBy: "\n")
      return lines.last == "" ? lines.dropLast() : lines
   }

   private func type(_ text: String)
   {
      options_text = text
      typed.type(text, host) { [weak self] in self?.set(.items, .strings(MenusPanel.options(in: $0))) }
      refresh()
   }

   private func press(_ word: String, _ preview: MenuPreview)
   {
      set(.script, .string("\(preview.script) \(word)".trimmed))
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   private func setting(_ field: MenuField, _ style: JsonObject) -> Node
   {
      let value = field.value(in: style)

      switch field.content
      {
         case .number(let range):
            return field.missing.is_null
               ? StylePanel.optional_number(field.label, value.integer, range, tip: field.tip) { [weak self] in
                    self?.set(field, .optional($0))
                 }
               : Node.number(field.label, value.integer ?? 0, range) { [weak self] in self?.set(field, .int($0)) }
                    .with(tip: field.tip)

         case .word(let words):
            let names = words.map { $0.replacingOccurrences(of: "_", with: " ") }
            let shown = value.text.flatMap(words.firstIndex).map { names[$0] }
            return Node.choice(field.label, names, shown) { [weak self] name in
               self?.set(field, .optional(names.firstIndex(of: name).map { words[$0] }))
            }.with(tip: field.tip)

         case .sprite:
            return Node.text(field.label, value.text ?? "", names: project.keys(AssetCompiler.Kind.SPRITE),
                             placeholder: "(no arrows)") { [weak self] in
               self?.set(field, $0.trimmed.isEmpty ? .null : .string($0.trimmed))
            }.with(tip: field.tip)

         case .keys:
            return keys(field, value.array?.texts ?? [])
      }
   }

   private func keys(_ field: MenuField, _ chosen: [String]) -> Node
   {
      let boxes = TextBoxRules.KEYS.map { key in
         Node.check(key.capitalized, chosen.contains(key)) { [weak self] is_on in
            self?.set(field, .strings(TextBoxRules.KEYS.filter { $0 == key ? is_on : chosen.contains($0) }))
         }
      }
      let rows = stride(from: 0, to: boxes.count, by: MenusPanel.KEYS_IN_ROW).map {
         Node.row(Array(boxes[$0..<min(boxes.count, $0 + MenusPanel.KEYS_IN_ROW)]))
      }
      return .group(field.label, .column(rows))
   }

   private func form(_ style: JsonObject) -> [Node]
   {
      let small = MenuField.ALL.filter { $0.key != MenuStyles.CANCEL_KEYS }
      let keys = MenuField.ALL.filter { $0.key == MenuStyles.CANCEL_KEYS }
      return StylePanel.pairs(small.map { setting($0, style) }) + keys.map { setting($0, style) }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   /// The codes of the options' texts; one that begins with "text:" names a text of a table.
   private func codes(_ options: [String]) throws -> [[Int]]
   {
      return try options.map { option in
         // Tables are often named after the first part of their keys.
         let stem = option.dropFirst("text:".count).split(separator: ".").first.map(String.init) ?? ""
         let text = option.hasPrefix("text:") ? workspace.text(option) { Files.name(of: $0.path).hasPrefix(stem + ".") }
                                              : option
         return try workspace.settings.encode(text, "menu option")
      }
   }

   private func run(_ style: JsonObject, _ preview: MenuPreview, _ font: CompiledFont) throws -> MenuRun
   {
      let items = try codes(preview.items)
      let fonts = workspace.fonts.values.map { "\($0.path) \($0.revision)" }.sorted()
      let state = "\(JsonText.format_flat(.object(style))) \(items) \(fonts)"

      if let ran, ran.state == state
      {
         return ran.run
      }

      let run = try MenuRun(style, items, font, project.source, placeholders: workspace.settings.stand_ins(),
                            workspace.window_rules)
      ran = (state, run)
      bar.set_range(0...run.frames.count - 1, showing: run.frames.count - 1)
      return run
   }

   private func choices(_ preview: MenuPreview) -> [Node]
   {
      let kinds = MenuPreview.Kind.allCases
      let most = 0...MenusPanel.MOST

      func number(_ label: String, _ setting: MenuPreview.Setting, _ value: Int, from low: Int = 0,
                  _ tip: String) -> Node
      {
         return Node.number(label, value, low...max(low, MenusPanel.MOST, value)) { [weak self] in
            self?.set(setting, .int($0))
         }.with(tip: tip)
      }

      let is_typed = typed.text != nil || MenusPanel.options(in: options_text) == preview.items
      let options = CodeField(text: is_typed ? options_text : preview.items.joined(separator: "\n"), color: { _ in [] })
      { [weak self] in
         self?.type($0)
      }

      return [
         .row(.choice("Kind", kinds.map(\.label), preview.kind.label) { [weak self] name in
                 self?.set(.kind, .optional(kinds.first { $0.label == name }?.rawValue))
              },
              number("Columns", .columns, preview.columns, from: 1, "The columns of a grid")
                 .with(enabled: preview.kind == .grid),
              number("Rows shown", .shown, preview.shown, "The rows a list shows at once")
                 .with(enabled: preview.kind == .list),
              number("First option", .cursor, preview.cursor, "The option the cursor starts on, counted from 0")),
         .row(.check("Can be closed", preview.cancel) { [weak self] in self?.set(.cancel, .bool($0)) },
              Node.check("Fit the window", preview.fits) { [weak self] in self?.set(.fit, .bool($0)) }
                 .with(tip: "Makes the window as large as the options need, as games do"),
              .number("Repeat after", preview.first_repeat, most) { [weak self] in
                 self?.set(.repeat, .integers([$0, preview.next_repeat]))
              }.with(tip: "Display frames until a held key counts again; 0: never"),
              .number("then every", preview.next_repeat, most) { [weak self] in
                 self?.set(.repeat, .integers([preview.first_repeat, $0]))
              }),
         .label("Options, one in a line; text:KEY shows that text of a table", .muted),
         Node(.code(options)).with(key: Key.OPTIONS, height: MenusPanel.OPTIONS_HEIGHT),
         .text("Keys", preview.script) { [weak self] in self?.set(.script, .string($0)) }
            .with(tip: "A word for each press: \(KeyScript.WORDS.joined(separator: ", ")); down*40 holds a key, up+a " +
                       "presses two, wait 10 waits"),
         .row(MenusPanel.KEY_BUTTONS.map { label, word in
            .button(label) { [weak self] in self?.press(word, preview) }
         } + [.button("Clear") { [weak self] in self?.set(.script, "") }])]
   }

   private func preview(_ style: JsonObject) -> (checked: JsonObject, node: Node)
   {
      let preview = MenuPreview(style)

      guard let font = workspace.compiled_font(style["font"].words) else
      {
         let hint = Node.label("No preview: the style's font is no font of this manifest.", .error)
         return (style, .column(choices(preview) + [hint]))
      }

      do
      {
         let run = try run(style, preview, font)
         let picture = PixelPicture(run.screen(bar.frame, project.source), zoom: MenusPanel.ZOOM)
         return (run.style, .column(choices(preview) + [
            Node(.embedded(bar)).with(key: "frames"), .label(run.summary, .muted),
            .scroll(Node(.picture(picture)).with(key: Key.PREVIEW)).with(fills: true)]))
      }
      catch
      {
         return (style, .column(choices(preview) + [.label(words(for: error), .error)]))
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let styles = project.assets(AssetCompiler.Kind.TEXT_BOX)

      if key == nil || !keys.contains(key ?? "")
      {
         key = styles.first(where: MenuStyles.has_menu)?["key"].words ?? keys.first
      }

      let rows = styles.map {
         ListEntry($0["key"].words, $0["key"].words, detail: MenuStyles.has_menu($0) ? "menu" : "")
      }
      let has = style.map(MenuStyles.has_menu) == true
      let list = Node.column(
         .label("Text box styles"),
         Node(.list(EntryList(rows, selected: key) { [weak self] in self?.pick($0) })).with(key: Key.STYLES,
                                                                                            fills: true),
         .row(.button("Give menu") { [weak self] in self?.set_menu(true) }.with(enabled: style != nil && !has),
              .button("Remove menu") { [weak self] in self?.set_menu(false) }.with(enabled: has)))
         .with(width: StylePanel.LIST_WIDTH)

      guard let style, has else
      {
         let hint = style == nil ? "There are no text box styles yet: add one on the Text boxes tab."
                                 : "This style has no menu. Give it one to change how it looks."
         return .split(is_horizontal: true, list, Node.label(hint, .muted).with(fills: true))
      }

      let (checked, shown) = preview(style)
      let said = checks(checked, workspace.compiled_font(style["font"].words), keys: nil,
                        fine: "The engine draws this menu as shown.")
      return .split(is_horizontal: true, list, .scroll(.column(said + form(style))).with(fills: true),
                    shown.with(width: MenusPanel.PREVIEW_WIDTH))
   }
}
