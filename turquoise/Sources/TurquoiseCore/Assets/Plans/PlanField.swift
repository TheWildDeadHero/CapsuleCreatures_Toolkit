import Foundation

/// The lists of a screen plan.
enum PlanSection: String, CaseIterable
{
   case layers, palettes, windows, sheets, sprites

   var title: String { self == .sheets ? "Sprite sheets" : rawValue.capitalized }
}

/// A setting of an item in one of a plan's lists.
struct PlanField
{
   enum Content
   {
      case number(ClosedRange<Int>)
      case flag
      case words([String])

      /// Words the engine has names for.
      case engine_words(KeyPath<PlanRules, [PlanRules.Word]>)

      /// The key of an asset of a kind, or an empty text.
      case asset(String)

      /// A name for the export.
      case name
   }

   let key: String
   let label: String
   let content: Content

   /// What a new item has, and what an item without the setting means.
   let missing: Json
   let tip: String

   private init(_ key: String, _ label: String, _ content: Content, _ missing: Json, _ tip: String)
   {
      (self.key, self.label, self.content, self.missing, self.tip) = (key, label, content, missing, tip)
   }

   static let MAX_TAG = 0xFFFE
   static let LAYERS = 4
   static let PRIORITIES = 4
   static let CHAR_BLOCKS = 4
   static let SCREEN_BLOCKS = 32
   static let MAX_SCREEN_SIZE = 3
   static let SPRITE_TILES = 1024
   static let BANKS = ScreenEntry.MAX_BANK + 1
   static let NAME = "name"
   static let BACKGROUND = "bg"
   static let SPRITE = "obj"

   private static let PLACE = -0x8000...0x7FFF
   private static let MAX_CELLS = 64
   private static let MAX_MAP_OFFSET = 0x1000
   private static let MAX_OBJ_SIZE = 3
   private static let MAX_SUBPRIORITY = 0xFF
   private static let NAME_PATTERN = "^[a-z][a-z0-9_]*$"
   private static let TILE = 0...ScreenEntry.MAX_TILE
   private static let BANK = 0...ScreenEntry.MAX_BANK
   private static let LAYER = 0...LAYERS - 1
   private static let PRIORITY = 0...PRIORITIES - 1
   private static let FLAGS = ["1": true, "true": true, "on": true, "yes": true, "0": false, "false": false,
                               "off": false,
                               "no": false]

   private typealias Kind = AssetCompiler.Kind

   /// The settings of each list's items, in the order forms show them.
   static let ALL: [PlanSection: [PlanField]] =
   [
      .layers: [
         PlanField("bg", "Background layer", .number(LAYER), 0, "Which of the four background layers this is"),
         PlanField("char_block", "Tile block", .number(0...CHAR_BLOCKS - 1), 0, "The 16 KB block its tiles lie in"),
         PlanField("screen_block", "Map block", .number(0...SCREEN_BLOCKS - 1), .int(SCREEN_BLOCKS - 1),
                   "The first 2 KB block its map lies in"),
         PlanField("screen_size", "Map size", .number(0...MAX_SCREEN_SIZE), 0,
                   "0: 32 x 32 cells, 1: 64 x 32, 2: 32 x 64, 3: 64 x 64; a layer that turns: 16 x 16 and doubled"),
         PlanField("bpp8", "256 colors", .flag, false, "Its tiles have 256 colors; always so for a layer that turns"),
         PlanField("priority", "Priority", .number(PRIORITY), 0, "0 is in front"),
         PlanField("first_tile", "First tile", .number(TILE), 0, "The tile that loads and fills count from"),
         PlanField("tiles", "Tiles", .asset(Kind.TILES), "", "Tiles loaded into its block, for the preview"),
         PlanField("tiles_offset", "Tiles go to", .number(TILE), 0, "Where the tiles go, counted from the first tile"),
         PlanField("tilemap", "Tilemap", .asset(Kind.TILEMAP), "", "The map copied into the layer, for the preview"),
         PlanField("tilemap_offset", "Map goes to", .number(0...MAX_MAP_OFFSET), 0, "The first map entry it writes"),
         PlanField("shown", "Shown", .flag, true, "Shown as soon as the screen is set up"),
         PlanField("scroll_x", "Scroll across", .number(PLACE), 0, "Pixels"),
         PlanField("scroll_y", "Scroll down", .number(PLACE), 0, "Pixels"),
         PlanField("later", "Applied later", .flag, false,
                   "The screen sets it up later by itself; not part of the plan"),
      ],
      .palettes: [
         PlanField("palette", "Palette", .asset(Kind.PALETTE), "", "The palette that is loaded"),
         PlanField("target", "For", .words([BACKGROUND, SPRITE]), .string(BACKGROUND),
                   "Backgrounds, at a bank; or sprites, under a tag"),
         PlanField("bank", "Bank", .number(BANK), 0, "Backgrounds: the first bank it goes to"),
         PlanField("tag", "Tag", .number(0...MAX_TAG), 0, "Sprites: the number sprites know it by"),
         PlanField("from_bank", "From bank", .number(0...2 * BANKS - 1), 0,
                   "The first bank of the palette that is loaded"),
         PlanField("banks", "Banks", .number(1...BANKS), 1, "How many are loaded; sprites: one for each tag"),
      ],
      .windows: [
         PlanField(NAME, "Name", .name, "window", "Its name in the exported file"),
         PlanField("bg", "Background layer", .number(LAYER), 0, "The layer it is shown on"),
         PlanField("x", "Left", .number(0...MAX_CELLS - 1), 1, "Its left column, in cells"),
         PlanField("y", "Top", .number(0...MAX_CELLS - 1), 1, "Its top row, in cells"),
         PlanField("w", "Width", .number(1...MAX_CELLS), 8, "Cells across"),
         PlanField("h", "Height", .number(1...MAX_CELLS), 2, "Cells down"),
         PlanField("first_tile", "First tile", .number(TILE), 1, "Its first tile in the layer's block"),
         PlanField("palette", "Palette bank", .number(BANK), 0, "The bank of its colors"),
         PlanField("fill", "Fill", .number(0...Quantizer.MAX_COLORS), 1, "The color it is cleared to, for the preview"),
      ],
      .sheets: [
         PlanField("tag", "Tag", .number(0...MAX_TAG), 1, "The number sprites know it by"),
         PlanField("tiles", "Tiles", .asset(Kind.TILES), "", "The tiles loaded, of 16 colors"),
         PlanField("reserve", "Reserved tiles", .number(0...SPRITE_TILES), 0,
                   "Without tiles: how many are kept free for the screen to draw"),
      ],
      .sprites: [
         PlanField(NAME, "Name", .name, "sprite", "Its name in the exported file"),
         PlanField("sheet", "Sheet tag", .number(0...MAX_TAG), 1, "The sheet its tiles come from"),
         PlanField("palette_tag", "Palette tag", .number(0...MAX_TAG), 0, "The palette of its colors"),
         PlanField("shape", "Shape", .engine_words(\.shapes), "square", "Square, wide or tall"),
         PlanField("size", "Size", .number(0...MAX_OBJ_SIZE), 1, "With the shape, how many pixels it has"),
         PlanField("x", "Center across", .number(PLACE), .int(ScreenText.WIDTH / 2), "Pixels"),
         PlanField("y", "Center down", .number(PLACE), .int(ScreenText.HEIGHT / 2), "Pixels"),
         PlanField("priority", "Priority", .number(PRIORITY), 0, "0 is in front, also of layers of the same priority"),
         PlanField("subpriority", "Order", .number(0...MAX_SUBPRIORITY), 0, "Lower is in front among equal priorities"),
         PlanField("frame", "Tile shown", .number(0...SPRITE_TILES - 1), 0, "Counted from the sheet's first"),
         PlanField("hflip", "Flip H", .flag, false, "Mirrored left to right"),
         PlanField("vflip", "Flip V", .flag, false, "Mirrored top to bottom"),
         PlanField("mode", "Drawn", .engine_words(\.modes), "normal",
                   "Normal, blended with what is behind, or as a window"),
         PlanField("affine", "Turns", .engine_words(\.affine), "off", "Double: drawn in a box twice its size"),
      ],
   ]

   static func find(_ section: PlanSection, _ key: String) throws -> PlanField
   {
      let fields = ALL[section] ?? []

      guard let found = fields.first(where: { $0.key == key }) else
      {
         let known = fields.map(\.key).joined(separator: ", ")
         throw DocumentError("\(section.rawValue) have no field \(JsonText.repr(.string(key))) (known: \(known))")
      }

      return found
   }

   static func is_name(_ name: String) -> Bool
   {
      return name.range(of: NAME_PATTERN, options: .regularExpression) != nil && !name.contains("\n")
   }

   /// The words the setting takes, or none.
   func words(_ rules: PlanRules) -> [String]
   {
      switch content
      {
         case .words(let words): return words
         case .engine_words(let list): return rules[keyPath: list].map(\.word)
         default: return []
      }
   }

   /// A value as the plan keeps it; throws when it doesn't fit.
   func checked(_ value: Json, _ rules: PlanRules) throws -> Json
   {
      let shown = JsonText.repr(value)

      switch content
      {
         case .number(let range):
            let number = value.integer ?? value.text.flatMap(PythonNumber.parse)

            if value.text != nil && number == nil
            {
               throw DocumentError("\(key): a number, got \(shown)")
            }

            guard let number, range.contains(number) else
            {
               throw DocumentError("\(key): \(range.lowerBound)-\(range.upperBound), got " +
                                   "\(number.map(String.init) ?? shown)")
            }

            return .int(number)

         case .flag:
            if let word = value.text
            {
               guard let flag = PlanField.FLAGS[word.lowercased()] else
               {
                  throw DocumentError("\(key): on or off, got \(shown)")
               }

               return .bool(flag)
            }

            guard value.flag != nil else
            {
               throw DocumentError("\(key): true or false, got \(shown)")
            }

         case .words, .engine_words:
            let words = words(rules)

            guard let word = value.text, words.contains(word) else
            {
               throw DocumentError("\(key): one of \(words.joined(separator: ", ")), got \(shown)")
            }

         case .asset(let kind):
            let text = try word(value)

            guard text.isEmpty || text.hasPrefix(kind + ":") else
            {
               throw DocumentError("\(key): a \(kind) key (\(kind):NAME), got \(shown)")
            }

         case .name:
            guard try PlanField.is_name(word(value)) else
            {
               throw DocumentError("\(key): snake_case (the export's names), got \(shown)")
            }
      }

      return value
   }

   private func word(_ value: Json) throws -> String
   {
      guard let text = value.text else
      {
         throw DocumentError("\(key): a word, got \(JsonText.repr(value))")
      }

      return text
   }
}

/// An item of one of a plan's lists, with what it leaves out filled in.
struct PlanItem
{
   let section: PlanSection
   let data: JsonObject

   subscript(_ key: String) -> Json
   {
      return data.get(key, missing: (PlanField.ALL[section] ?? []).first { $0.key == key }?.missing ?? .null)
   }

   /// A number, kept inside what the setting allows, so a broken plan can still be drawn.
   func number(_ key: String) -> Int
   {
      let value = self[key].integer ?? 0

      guard case .number(let range) = (PlanField.ALL[section] ?? []).first(where: { $0.key == key })?.content else
      {
         return value
      }

      return max(range.lowerBound, min(range.upperBound, value))
   }

   func flag(_ key: String) -> Bool { self[key].is_truthy }
   func text(_ key: String) -> String { self[key].text ?? "" }
}
