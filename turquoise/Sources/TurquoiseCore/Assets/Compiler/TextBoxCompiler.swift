/// The picture a text box shows when it waits.
struct CompiledArrow
{
   /// All its rows, 8 pixels across.
   let image: IndexedImage

   /// The rows shown at once.
   let height: Int

   /// The first row shown in each step.
   let steps: [Int]

   /// Display frames between two steps.
   let delay: Int
}

/// A text box style as the engine's compiler reads it.
struct CompiledTextBox
{
   /// The key of its font.
   let font: Int

   /// The keys of the fonts a text's font control picks, by number.
   let fonts: [Int: Int]

   /// The window settings the style gives; "typing" and "speedup" as the place of their word.
   let window: [String: Int]

   /// The frame settings the style gives.
   let frame: [String: Int]

   /// Its waiting arrow, or nil.
   let arrow: CompiledArrow?

   /// Its menu's settings, or nil: numbers, a word as its place in the list of words, keys as bits.
   let menu: [String: Int]?

   /// The colors of the window's palette bank and of the frame's, or nil.
   let palette: [Int]?
   let frame_palette: [Int]?

   /// The frame's nine tiles, in reading order, or nil.
   let frame_tiles: [Tile]?
}

/// Compiles text box styles.
enum TextBoxCompiler
{
   private static let ARROW_IMAGE = "arrow_image"
   private static let ARROW_KEYS: Set = ["image", "height", "steps", "delay"]
   private static let FRAME_ART: Set = ["image", "palette"]

   /// Compiles a style.
   static func compile(_ asset: JsonObject, _ source: AssetSource, _ where_: String) throws -> CompiledTextBox
   {
      let window = asset.get("window", missing: [:])
      let frame = asset.get("frame", missing: [:])
      var settings = try numbers(without(window, [ARROW_IMAGE]), TextBoxRules.WINDOW,
                                 TextBoxRules.WINDOW_WORDS.map(\.key), "\(where_): window")

      for (key, words) in TextBoxRules.WINDOW_WORDS
      {
         settings[key] = try word(window.object?.get(key, missing: .string(words[0])) ?? .null, words,
                                  "\(where_): window \(key)")
      }

      let frame_settings = try numbers(without(frame, FRAME_ART), TextBoxRules.FRAME, [], "\(where_): frame")
      let fonts = try control_fonts(asset.get("fonts", missing: [:]), where_)
      let arrow = window.object?[ARROW_IMAGE] ?? .null
      let read_arrow = try arrow.is_null ? nil : arrow_image(arrow, source, where_)
      let menu = try asset.has("menu") ? menu(asset["menu"], where_) : nil
      let palette = try asset.has("palette") ? AssetValues.palette(asset["palette"], JsonObject(), "\(where_) palette")
                                             : nil
      let art = frame.object ?? JsonObject()
      let frame_palette = try art.has("palette")
         ? AssetValues.palette(art["palette"], JsonObject(), "\(where_) frame palette") : nil
      let tiles = try art.has("image") ? frame_tiles(art["image"], source, where_) : nil

      return CompiledTextBox(font: try font_key(asset["font"], "font", where_), fonts: fonts, window: settings,
                             frame: frame_settings, arrow: read_arrow, menu: menu, palette: palette,
                             frame_palette: frame_palette, frame_tiles: tiles)
   }

   /// An object without some keys; anything else stays as it is.
   private static func without(_ value: Json, _ keys: Set<String>) -> Json
   {
      guard let given = value.object else
      {
         return value
      }

      return .object(JsonObject(given.entries.filter { !keys.contains($0.0) }.map { ($0, $1) }))
   }

   private static func numbers(_ value: Json, _ ranges: [TextBoxRules.Number], _ words: [String],
                               _ where_: String) throws -> [String: Int]
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_) is an object of settings")
      }

      try Manifests.check_keys(value, Set(ranges.map(\.key) + words), where_)
      var read: [String: Int] = [:]

      for (key, number) in given.entries
      {
         if let range = ranges.first(where: { $0.key == key })?.range
         {
            guard let number = AssetValues.strict(number, range) else
            {
               throw ManifestError("\(where_) \(key) must be \(range.lowerBound)-\(range.upperBound)")
            }

            read[key] = number
         }
      }

      return read
   }

   private static func word(_ value: Json, _ words: [String], _ where_: String) throws -> Int
   {
      guard let place = value.text.flatMap({ words.firstIndex(of: $0) }) else
      {
         throw ManifestError("\(where_) is one of \(words.joined(separator: ", "))")
      }

      return place
   }

   private static func font_key(_ value: Json, _ what: String, _ where_: String) throws -> Int
   {
      guard value.text != nil else
      {
         throw ManifestError("\(where_): \(what) names a font asset (\"font:NAME\")")
      }

      return try AssetValues.key(value, "\(where_) \(what)")
   }

   /// The number a font control has in a style, or nil.
   static func control_number(_ text: String) -> Int?
   {
      guard text.allSatisfy({ $0.isASCII && $0.isNumber }), let number = Int(text),
            number < TextBoxRules.MAX_FONTS else
      {
         return nil
      }

      return number
   }

   private static func control_fonts(_ value: Json, _ where_: String) throws -> [Int: Int]
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_): fonts maps a Font control's number (\"0\"-\"254\") to a font asset")
      }

      var fonts: [Int: Int] = [:]

      for (number, font) in given.entries
      {
         guard let place = control_number(number) else
         {
            throw ManifestError("\(where_): fonts: \(JsonText.repr(.string(number))) is not a Font control number " +
                                "(0-\(TextBoxRules.MAX_FONTS - 1))")
         }

         fonts[place] = try font_key(font, "fonts \(number)", where_)
      }

      return fonts
   }

   private static func image(_ path: Json, _ source: AssetSource, _ where_: String,
                             _ what: String) throws -> IndexedImage
   {
      guard let name = path.text, AssetValues.is_relative(name) else
      {
         throw ManifestError("\(where_): \(what) is a relative path with '/' separators")
      }

      return try source.indices(path, where_)
   }

   /// Reads a waiting arrow's image and its steps.
   static func arrow_image(_ value: Json, _ source: AssetSource, _ where_: String) throws -> CompiledArrow
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_): arrow_image is an object (delay, height, image, steps)")
      }

      let most = TextBoxRules.MAX_ARROW_ROWS
      try Manifests.check_keys(value, ARROW_KEYS, "\(where_): arrow_image")
      let image = try image(given["image"], source, where_, "arrow_image image")

      guard image.w == TextBoxRules.ARROW_WIDTH, (1...most).contains(image.h), image.has_16_colors else
      {
         throw ManifestError("\(where_): arrow_image \(given["image"].words) must be \(TextBoxRules.ARROW_WIDTH) " +
                             "pixels wide, 1-\(most) rows, indices 0-\(Quantizer.MAX_COLORS)")
      }

      guard let height = AssetValues.strict(given.get("height", missing: .int(image.h)), 1...image.h) else
      {
         throw ManifestError("\(where_): arrow_image height must be 1-\(image.h)")
      }

      guard let steps = AssetValues.numbers(given.get("steps", missing: [0]), 0...image.h - 1),
            (1...most).contains(steps.count) else
      {
         throw ManifestError("\(where_): arrow_image steps are 1-\(most) rows of the image (0-\(image.h - 1))")
      }

      guard let delay = AssetValues.strict(given.get("delay", missing: 0), 0...most) else
      {
         throw ManifestError("\(where_): arrow_image delay must be 0-\(most)")
      }

      return CompiledArrow(image: image, height: height, steps: steps, delay: delay)
   }

   /// The nine tiles of a frame's image.
   static func frame_tiles(_ path: Json, _ source: AssetSource, _ where_: String) throws -> [Tile]
   {
      let side = TextBoxRules.FRAME_PIXELS
      let image = try image(path, source, where_, "frame image")

      guard image.w == side, image.h == side, image.has_16_colors else
      {
         throw ManifestError("\(where_): frame image \(path.words) must be \(side)x\(side) pixels, indices " +
                             "0-\(Quantizer.MAX_COLORS)")
      }

      return image.tiles
   }

   /// Reads a menu's settings.
   static func menu(_ value: Json, _ where_: String) throws -> [String: Int]
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_): menu is an object of settings")
      }

      try Manifests.check_keys(value, Set(TextBoxRules.MENU_ORDER), "\(where_): menu")
      var menu: [String: Int] = [:]

      for (key, range) in TextBoxRules.MENU where given.has(key)
      {
         guard let number = AssetValues.strict(given[key], range) else
         {
            throw ManifestError("\(where_): menu \(key) must be \(range.lowerBound)-\(range.upperBound)")
         }

         menu[key] = number
      }

      for (key, words) in TextBoxRules.MENU_WORDS where given.has(key)
      {
         menu[key] = try word(given[key], words, "\(where_): menu \(key)")
      }

      if given.has("cancel_keys")
      {
         let keys = given.array("cancel_keys")?.items.map { $0.text.flatMap(TextBoxRules.KEYS.firstIndex) } ?? [nil]

         guard !keys.contains(nil) else
         {
            throw ManifestError("\(where_): menu cancel_keys lists keys of " +
                                TextBoxRules.KEYS.joined(separator: ", "))
         }

         menu["cancel_keys"] = keys.compactMap { $0 }.reduce(0) { $0 | 1 << $1 }
      }

      if given.has("arrow_sprite")
      {
         guard given.text("arrow_sprite") != nil else
         {
            throw ManifestError("\(where_): menu arrow_sprite names a sprite asset (\"sprite:NAME\")")
         }

         menu["arrow_sprite"] = try AssetValues.key(given["arrow_sprite"], where_)
      }

      return menu
   }
}
