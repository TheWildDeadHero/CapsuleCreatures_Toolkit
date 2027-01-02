/// What the editor's preview of a menu shows; the game chooses that itself.
struct MenuPreview: Equatable
{
   /// The kinds of menus.
   enum Kind: String, CaseIterable
   {
      case column, grid, list, yes_no

      /// What the editor calls it.
      var label: String { self == .yes_no ? "yes / no" : rawValue }
   }

   /// Its settings in the manifest.
   enum Setting: String
   {
      case kind, items, columns, option_width, shown, cursor, cancel, script, `repeat`, fit, x, y
   }

   private static let NEW_ITEMS = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh"]
   private static let YES_NO_ITEMS = ["Yes", "No"]
   private static let EDITOR = "editor"
   private static let PREVIEW = "menu_preview"
   private static let NUMBERS: Set<Setting> = [.columns, .option_width, .shown, .cursor, .x, .y]
   private static let REPEAT_NUMBERS = 2

   var kind = Kind.column

   /// The options' texts; one that begins with "text:" names a text of the manifest's tables.
   var items = NEW_ITEMS

   /// A grid's columns, and the pixels of one; 0: as wide as its widest option needs.
   var columns = 2
   var option_width = 0

   /// The rows a list shows.
   var shown = 4

   /// The option the cursor starts on.
   var cursor = 0

   /// Whether the closing keys close the menu.
   var cancel = true

   /// The keys pressed in the preview.
   var script = "down down a"

   /// Display frames until a held key repeats, and from one repeat to the next.
   var first_repeat = 40
   var next_repeat = 5

   /// Whether the window is made as large as the options need.
   var fits: Bool

   /// The window's place, when it isn't the style's.
   var x: Int?
   var y: Int?

   /// Reads a style's preview.
   init(_ style: JsonObject)
   {
      let given = style.child(MenuPreview.EDITOR)?.child(MenuPreview.PREVIEW) ?? JsonObject()

      func number(_ setting: Setting) -> Int? { given.integer(setting.rawValue) }

      let cells = TextBoxStyles.number(style, "width") * TextBoxStyles.number(style, "height")
      fits = given[Setting.fit.rawValue].flag ?? (cells <= 1)
      kind = given.text(Setting.kind.rawValue).flatMap(Kind.init) ?? kind
      items = given.array(Setting.items.rawValue)?.items.map(\.words) ?? items
      items = kind == .yes_no && items.isEmpty ? MenuPreview.YES_NO_ITEMS : items
      columns = number(.columns) ?? columns
      option_width = number(.option_width) ?? option_width
      shown = number(.shown) ?? shown
      cursor = number(.cursor) ?? cursor
      cancel = given[Setting.cancel.rawValue].flag ?? cancel
      script = given.text(Setting.script.rawValue) ?? script
      (x, y) = (number(.x), number(.y))

      if let pair = given.array(Setting.repeat.rawValue)?.integers, pair.count == MenuPreview.REPEAT_NUMBERS
      {
         (first_repeat, next_repeat) = (pair[0], pair[1])
      }
   }

   /// Changes one setting of a style's preview. Run it inside an edit.
   static func set(_ project: AssetProject, _ key: String, _ setting: Setting, _ value: Json) throws
   {
      if setting == .script, let script = value.text
      {
         _ = try KeyScript.frames(script)
      }

      if NUMBERS.contains(setting), !value.is_null, AssetValues.strict(value, 0...Int.max) == nil
      {
         throw DocumentError("the preview's \(setting.rawValue) is a number from 0")
      }

      let preview = try TextBoxStyles.find(project, key).child_or_new(EDITOR).child_or_new(PREVIEW)

      if value.is_null
      {
         preview.remove(setting.rawValue)
      }
      else
      {
         preview[setting.rawValue] = value
      }
   }
}

/// Keys written as words, for previews: "down", "down*40" held for 40 display frames, "up+a" together, "wait 10".
enum KeyScript
{
   private static let WAIT = "wait"

   /// The pad's keys as a script writes them.
   static let WORDS = ["a", "b", "select", "start", "right", "left", "up", "down", "r", "l", "x", "y"]

   /// The bit of a key by its name.
   static func bit(_ name: String) -> Int { TextBoxRules.KEYS.firstIndex(of: name).map { 1 << $0 } ?? 0 }

   /// The keys held in each display frame, as bits.
   static func frames(_ script: String) throws -> [Int]
   {
      var words = script.replacingOccurrences(of: ",", with: " ").split(whereSeparator: \.isWhitespace)[...]
      var frames: [Int] = []

      while let word = words.popFirst()?.lowercased()
      {
         guard word != WAIT else
         {
            guard let count = words.popFirst().flatMap({ number($0) }) else
            {
               throw DocumentError("wait takes a number of frames")
            }

            frames += Array(repeating: 0, count: count)
            continue
         }

         let parts = word.split(separator: "*", maxSplits: 1, omittingEmptySubsequences: false)
         let count = parts.count > 1 && !parts[1].isEmpty ? number(parts[1]) : 1

         guard let count else
         {
            throw DocumentError("\(JsonText.repr(word)): KEY*n holds a key n frames")
         }

         let keys = parts[0].split(separator: "+", omittingEmptySubsequences: false).map(String.init)

         guard keys.allSatisfy(WORDS.contains) else
         {
            throw DocumentError("\(JsonText.repr(word)): the keys are \(WORDS.joined(separator: ", ")) " +
                                "(KEY*n holds, wait n waits)")
         }

         // A key is let go for a frame, so the same one again is another press.
         frames += Array(repeating: keys.map { bit($0.uppercased()) }.reduce(0, |), count: count) + [0]
      }

      return frames
   }

   private static func number(_ text: Substring) -> Int?
   {
      return text.allSatisfy { $0.isASCII && $0.isNumber } ? Int(text) : nil
   }
}
