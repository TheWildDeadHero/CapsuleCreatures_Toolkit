/// Reads and changes the text box styles of an asset manifest. Run the changes inside an edit of its document.
enum TextBoxStyles
{
   static let KEY_PREFIX = "text_box:"

   private static let KEYS: Set = ["key", "kind", "font", "fonts", "window", "frame", "menu", "palette"]
   private static let KIND = AssetCompiler.Kind.TEXT_BOX
   private static let WINDOW = TextBoxField.Group.window.rawValue
   private static let FRAME = TextBoxField.Group.frame.rawValue
   private static let ARROW_IMAGE = "arrow_image"
   private static let IMAGE = "image"
   private static let PALETTE = "palette"
   private static let FONTS = "fonts"
   private static let EDITOR = "editor"
   private static let PREVIEW = "preview"
   private static let COLORS = "colors"
   private static let FRAME_ENTRIES = "frame_entries"

   /// Colors a palette stores: the first of a bank is the backdrop's.
   private static let STORED_COLORS = TilesetCompiler.BANK_COLORS - 1

   /// A new style's window: two lines over the screen's bottom rows.
   private static let NEW_WINDOW: [(String, Json)] =
      [("x", 2), ("y", 15), ("width", 26), ("height", 4), ("top", 1), ("lines", 2), ("background", 1), ("ink", 2),
       ("shadow", 3)]
   private static let NEW_FRAME: [(String, Json)] = [("pad_left", 1)]

   /// The palette entries of a new frame's outer and inner line.
   static let NEW_FRAME_ENTRIES = [4, 5]

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Compiles a style, without looking for its fonts.
   static func compile(_ style: JsonObject, _ source: AssetSource) throws -> CompiledTextBox
   {
      let where_ = style["key"].words
      let bare = Manifests.strip(style)
      try Manifests.check_keys(.object(bare), KEYS, where_)
      return try TextBoxCompiler.compile(bare, source, where_)
   }

   /// The fonts a text's font control picks, by its number.
   static func control_fonts(_ style: JsonObject) -> [(number: Int, font: String)]
   {
      return (style.child(FONTS) ?? JsonObject()).entries.compactMap { number, font in
         TextBoxCompiler.control_number(number).map { ($0, font.words) }
      }
   }

   static func find(_ project: AssetProject, _ key: String) throws -> JsonObject
   {
      guard let style = project.assets(KIND).first(where: { $0["key"].words == key }) else
      {
         throw DocumentError("no text box style \(JsonText.repr(key))")
      }

      return style
   }

   /// A key with the prefix of text box styles.
   static func full_key(_ key: String) throws -> String
   {
      let name = key.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError("a style has a key (\(KEY_PREFIX)NAME)")
      }

      return name.hasPrefix(KEY_PREFIX) ? name : KEY_PREFIX + name
   }

   /// A number of a style, or the engine's.
   static func number(_ style: JsonObject, _ key: String, _ group: TextBoxField.Group = .window) -> Int
   {
      return TextBoxField.find(group, key)?.value(in: style) ?? 0
   }

   /// The settings of the arrow's picture, or nil.
   static func arrow_image(_ style: JsonObject) -> JsonObject? { style.child(WINDOW)?.child(ARROW_IMAGE) }

   /// The path of the frame's picture, or nil.
   static func frame_image(_ style: JsonObject) -> String?
   {
      return style.child(FRAME)?.text(IMAGE).flatMap { $0.isEmpty ? nil : $0 }
   }

   /// The colors a style stores for the bank of its window or its frame, or nil.
   static func palette(_ style: JsonObject, _ group: TextBoxField.Group) -> [String]?
   {
      return (group == .window ? style : style.child(FRAME))?.array(PALETTE)?.items.map(\.words)
   }

   /// How the editor shows a style: colors and a frame of its own.
   static func preview(_ style: JsonObject) -> JsonObject { style.child(EDITOR)?.child(PREVIEW) ?? JsonObject() }

   /// The palette entries of a drawn frame's outer and inner line.
   static func frame_entries(_ style: JsonObject) -> [Int]
   {
      let given = preview(style).array(FRAME_ENTRIES)?.integers ?? []
      return given.count < NEW_FRAME_ENTRIES.count ? NEW_FRAME_ENTRIES : given
   }

   /// The box a text table gets for texts of this style: the window's width without its margin, and its lines.
   static func fit_box(_ style: JsonObject) -> (width: Int, lines: Int)
   {
      let width = number(style, "width") * TextWindowRules.TILE - number(style, "left")
      return (max(0, width), number(style, "lines"))
   }

   /// How the style's window types. The arrow's picture is left out when it doesn't compile.
   static func settings(_ style: JsonObject, _ source: AssetSource) -> TextWindowSettings
   {
      func value(_ key: String) -> Int { number(style, key) }

      let arrow = arrow_image(style).flatMap {
         try? TextBoxCompiler.arrow_image(.object($0), source, style["key"].words)
      }

      return TextWindowSettings(
         width: value("width"), height: value("height"), left: value("left"), top: value("top"), lines: value("lines"),
         ink: value("ink"), shadow: value("shadow"), background: value("background"),
         typing: TextWindowSettings.Typing(rawValue: value("typing")) ?? .interval,
         speedup: TextWindowSettings.Speedup(rawValue: value("speedup")) ?? .rest,
         frames_per_char: value("frames_per_char"), scroll_speed: value("scroll_speed"),
         char_delay: value("char_delay"), lead_frames: value("lead_frames"),
         arrow: TextBoxField.find(.window, "arrow")?.value(in: style), arrow_image: arrow)
   }

   // -- styles -------------------------------------------------------------------------------------------------------

   /// Adds a style.
   /// - Parameters:
   ///   - font: the key of its font, or nil.
   ///   - like: the style to copy, or nil for a new one.
   static func add(_ project: AssetProject, _ key: String, font: String? = nil, like: String? = nil) throws
   {
      let key = try full_key(key)
      try project.check_new_key(.string(key))
      let style = try like.map { try find(project, $0).copy() } ?? new_style(key, font)
      style["key"] = .string(key)

      if let font
      {
         style["font"] = .string(font)
      }

      try project.add(style)
   }

   private static func new_style(_ key: String, _ font: String?) -> JsonObject
   {
      let style = JsonObject([("key", .string(key)), ("kind", .string(KIND))])

      if let font
      {
         style["font"] = .string(font)
      }

      style[WINDOW] = .object(JsonObject(NEW_WINDOW))
      style[FRAME] = .object(JsonObject(NEW_FRAME))
      let preview = JsonObject([(FRAME_ENTRIES, .integers(NEW_FRAME_ENTRIES)),
                                (COLORS, .strings(TextPens.DEFAULT_COLORS.map(\.manifest_text)))])
      style[EDITOR] = .object(JsonObject([(PREVIEW, .object(preview))]))
      return style
   }

   static func rename(_ project: AssetProject, _ key: String, to new: String) throws
   {
      let style = try find(project, key)
      let new = try full_key(new)
      try project.check_new_key(.string(new), ignoring: style)
      style["key"] = .string(new)
   }

   static func remove(_ project: AssetProject, _ key: String) throws
   {
      _ = try find(project, key)
      try project.remove(key)
   }

   // -- settings -----------------------------------------------------------------------------------------------------

   /// Changes a part of a style; a part that is empty then is taken out.
   private static func change(_ style: JsonObject, _ group: TextBoxField.Group,
                              _ change: (JsonObject) throws -> Void) throws
   {
      let part = style.child_or_new(group.rawValue)
      try change(part)

      if part.count == 0
      {
         style.remove(group.rawValue)
      }
   }

   private static func put(_ value: Json?, _ key: String, in object: JsonObject)
   {
      if let value
      {
         object[key] = value
      }
      else
      {
         object.remove(key)
      }
   }

   /// Sets a number or a word of a style.
   /// - Parameter value: a word as its place among the words; nil leaves the setting out.
   static func set(_ project: AssetProject, _ key: String, _ field: TextBoxField, _ value: Int?) throws
   {
      let style = try find(project, key)

      if let value, !field.range.contains(value)
      {
         throw DocumentError(field.words.isEmpty
            ? "\(field.key) is \(field.range.lowerBound)-\(field.range.upperBound)"
            : "\(field.key) is one of \(field.words.joined(separator: ", "))")
      }

      try change(style, field.group) { part in
         put(value.map { field.words.isEmpty ? .int($0) : .string(field.words[$0]) }, field.key, in: part)
      }
   }

   /// Sets the font, or leaves it out.
   static func set_font(_ project: AssetProject, _ key: String, _ font: String?) throws
   {
      try put(font.flatMap { $0.isEmpty ? nil : .string($0) }, "font", in: find(project, key))
   }

   /// Sets the font a number of the font control picks, or takes the number out.
   static func set_control_font(_ project: AssetProject, _ key: String, _ number: Int, _ font: String?) throws
   {
      guard (0..<TextBoxRules.MAX_FONTS).contains(number) else
      {
         throw DocumentError("a Font control's number is 0-\(TextBoxRules.MAX_FONTS - 1)")
      }

      let style = try find(project, key)
      let table = style.child_or_new(FONTS)
      put(font.flatMap { $0.isEmpty ? nil : .string($0) }, String(number), in: table)
      let sorted = table.entries.sorted { (Int($0.0) ?? 0) < (Int($1.0) ?? 0) }
      put(sorted.isEmpty ? nil : .object(JsonObject(sorted.map { ($0, $1) })), FONTS, in: style)
   }

   /// Stores the colors of the window's or the frame's palette bank, without the backdrop, or leaves them out.
   static func set_palette(_ project: AssetProject, _ key: String, _ group: TextBoxField.Group,
                           _ colors: [Color8]?) throws
   {
      let style = try find(project, key)
      let stored = colors.map { Json.strings($0.map(\.manifest_text)) }

      if let colors, !(1...STORED_COLORS).contains(colors.count)
      {
         throw DocumentError("a palette is 1-\(STORED_COLORS) colours (#rrggbb) for entries 1-\(STORED_COLORS)")
      }

      if group == .window
      {
         put(stored, PALETTE, in: style)
      }
      else
      {
         try change(style, .frame) { put(stored, PALETTE, in: $0) }
      }
   }

   /// Sets the picture of the frame's nine tiles, or leaves it out.
   static func set_frame_image(_ project: AssetProject, _ key: String, _ path: String?) throws
   {
      let style = try find(project, key)
      let path = try path.map(image_path)
      try change(style, .frame) { put(path, IMAGE, in: $0) }
   }

   /// Sets the arrow's picture and its steps.
   /// - Parameter height: the rows shown at once, or nil for all of the picture's.
   static func set_arrow(_ project: AssetProject, _ key: String, _ image: String, height: Int?, steps: [Int],
                         delay: Int) throws
   {
      let style = try find(project, key)
      let arrow = JsonObject([(IMAGE, try image_path(image)), ("steps", .integers(steps)), ("delay", .int(delay))])

      if let height
      {
         arrow["height"] = .int(height)
      }

      try change(style, .window) { $0[ARROW_IMAGE] = .object(arrow) }
   }

   static func remove_arrow(_ project: AssetProject, _ key: String) throws
   {
      try change(find(project, key), .window) { $0.remove(ARROW_IMAGE) }
   }

   private static func image_path(_ text: String) throws -> Json
   {
      guard let path = AssetValues.tidy_path(text) else
      {
         throw DocumentError("an image is a path relative to the manifest")
      }

      return .string(path)
   }

   // -- the preview's own settings -----------------------------------------------------------------------------------

   private static func new_preview(_ style: JsonObject) -> JsonObject
   {
      return style.child_or_new(EDITOR).child_or_new(PREVIEW)
   }

   /// Sets the colors a style without a palette is shown in.
   static func set_preview_colors(_ project: AssetProject, _ key: String, _ colors: [Color8]) throws
   {
      try new_preview(find(project, key))[COLORS] = .strings(colors.map(\.manifest_text))
   }

   /// Sets the palette entries of the lines of a frame without a picture.
   static func set_frame_entries(_ project: AssetProject, _ key: String, outer: Int, inner: Int) throws
   {
      let style = try find(project, key)

      guard [outer, inner].allSatisfy((0..<TilesetCompiler.BANK_COLORS).contains) else
      {
         throw DocumentError("frame_entries are \(NEW_FRAME_ENTRIES.count) palette entries (outer, inner)")
      }

      new_preview(style)[FRAME_ENTRIES] = .integers([outer, inner])
   }
}
