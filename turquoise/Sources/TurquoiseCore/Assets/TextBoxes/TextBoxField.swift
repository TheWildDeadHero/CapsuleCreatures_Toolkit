/// One setting of a text box style: a number or a word of its window or its frame.
struct TextBoxField
{
   /// The part of a style a setting belongs to.
   enum Group: String
   {
      case window, frame
   }

   let group: Group

   /// Its name in the manifest.
   let key: String

   /// What the editor calls it, and what it says about it.
   let label: String
   let tip: String

   /// What the engine takes when it is left out; nil: leaving it out means something of its own.
   let missing: Int?

   /// The words it is one of, or nothing for a number.
   var words: [String] = []

   var is_optional: Bool { missing == nil }

   /// The values it takes; a word counts as its place among the words.
   var range: ClosedRange<Int>
   {
      let ranges = group == .window ? TextBoxRules.WINDOW : TextBoxRules.FRAME
      return words.isEmpty ? ranges.first { $0.key == key }?.range ?? 0...0 : 0...words.count - 1
   }

   private static func window(_ key: String, _ label: String, _ missing: Int?, _ tip: String) -> TextBoxField
   {
      return TextBoxField(group: .window, key: key, label: label, tip: tip, missing: missing,
                          words: TextBoxRules.WINDOW_WORDS.first { $0.key == key }?.words ?? [])
   }

   private static func frame(_ key: String, _ label: String, _ tip: String) -> TextBoxField
   {
      return TextBoxField(group: .frame, key: key, label: label, tip: tip, missing: 0)
   }

   /// Every setting, in the order of the engine's structures.
   static let ALL =
   [
      window("bg", "Layer", 0, "The background layer the box is drawn on"),
      window("char_block", "Tile block", nil, "The block of tiles the window uses; else the layer's own"),
      window("first_tile", "First tile", 0, "The first tile the window takes; it needs one for each of its cells"),
      window("palette_bank", "Palette bank", 0, "The palette bank of the window's cells"),
      window("x", "Column", 0, "The window's left cell on the layer's map"),
      window("y", "Row", 0, "The window's top cell on the layer's map"),
      window("width", "Cells across", 0, "The window's width in cells"),
      window("height", "Cells down", 0, "The window's height in cells"),
      window("left", "Left margin", 0, "Pixels from the window's left edge to the start of a line"),
      window("top", "Top margin", 0, "Pixels from the window's top edge to the first line"),
      window("lines", "Lines", 1, "Lines the window shows"),
      window("ink", "Letter color", 1, "The palette entry of the letters"),
      window("shadow", "Shadow color", 2, "The palette entry of the letters' shadow"),
      window("background", "Background color", 0, "The palette entry of the empty window"),
      window("frames_per_char", "Frames per letter", 1,
             "Display frames from a letter to the next when letters come at intervals; 0: all at once"),
      window("scroll_speed", "Scroll speed", 1, "Pixels a scroll moves in a display frame; 0: at once"),
      window("arrow", "Waiting glyph", nil, "The code of the glyph that blinks while a prompt waits"),
      window("typing", "Typing", 0, "Letters at intervals, or a wait after every code that is read"),
      window("char_delay", "Frames per code", 0, "With the counter: display frames after each code"),
      window("speedup", "Speed-up", 0, "What the buttons do while the text types: the rest at once, each letter " +
             "without its wait, or nothing"),
      window("lead_frames", "Frames before the text", 0, "With the counter: display frames before the first code"),
      frame("first_tile", "First tile", "The first of the frame's nine tiles, in the window's tile block"),
      frame("palette_bank", "Palette bank", "The palette bank of the frame's cells"),
      frame("pad_left", "Space left", "Empty cells between the window and the frame at the left"),
      frame("pad_top", "Space above", "Empty cells between the window and the frame at the top"),
      frame("pad_right", "Space right", "Empty cells between the window and the frame at the right"),
      frame("pad_bottom", "Space below", "Empty cells between the window and the frame at the bottom"),
   ]

   /// A setting by its name, or nil.
   static func find(_ group: Group, _ key: String) -> TextBoxField?
   {
      return ALL.first { $0.group == group && $0.key == key }
   }

   /// The setting in a style, or what the engine takes without it; nil when it is left out and optional.
   func value(in style: JsonObject) -> Int?
   {
      let given = style.child(group.rawValue)?[key]
      return (words.isEmpty ? given?.integer : given?.text.flatMap { words.firstIndex(of: $0) }) ?? missing
   }
}
