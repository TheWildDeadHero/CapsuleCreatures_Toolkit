/// The settings of a text box style, with the values each takes.
enum TextBoxRules
{
   /// A number's setting and its range.
   typealias Number = (key: String, range: ClosedRange<Int>)

   /// A setting that is one of some words.
   typealias Word = (key: String, words: [String])

   private static let BYTE = 0...255
   private static let TILE = 0...1023
   private static let BANK = 0...15
   private static let CELL = 0...63
   private static let PAD = 0...31
   private static let SCREEN_CELLS = 1...32
   private static let GLYPH = 0...254
   private static let LAYER = 0...3
   private static let SOUND = 0...65535

   /// Most fonts a text's font control picks from.
   static let MAX_FONTS = 255

   /// Pixels across an arrow image; most rows of one, and its longest delay.
   static let ARROW_WIDTH = 8
   static let MAX_ARROW_ROWS = 255

   /// Pixels across and down a frame's image: three by three tiles.
   static let FRAME_PIXELS = 24

   static let WINDOW: [Number] =
   [
      ("bg", LAYER), ("char_block", LAYER), ("first_tile", TILE), ("palette_bank", BANK), ("x", CELL), ("y", CELL),
      ("width", SCREEN_CELLS), ("height", SCREEN_CELLS), ("left", BYTE), ("top", BYTE), ("lines", 1...255),
      ("ink", BANK), ("shadow", BANK), ("background", BANK), ("frames_per_char", BYTE), ("scroll_speed", BYTE),
      ("arrow", GLYPH), ("char_delay", BYTE), ("lead_frames", BYTE),
   ]

   static let WINDOW_WORDS: [Word] = [("typing", ["interval", "counter"]), ("speedup", ["rest", "per_frame", "none"])]

   static let FRAME: [Number] = [("first_tile", TILE), ("palette_bank", BANK), ("pad_left", PAD), ("pad_top", PAD),
                                 ("pad_right", PAD), ("pad_bottom", PAD)]

   static let MENU: [Number] =
   [
      ("option_x", BYTE), ("cursor_x", BYTE), ("top", BYTE), ("row_height", BYTE), ("cursor_width", BYTE),
      ("cursor_height", BYTE), ("cursor", GLYPH), ("wrap_above", BYTE), ("input_delay", BYTE), ("sound_move", SOUND),
      ("sound_choose", SOUND), ("sound_cancel", SOUND), ("sound_open", SOUND), ("arrow_up", BYTE),
      ("arrow_down", BYTE), ("arrow_amplitude", BYTE), ("arrow_speed", BYTE),
   ]

   static let MENU_WORDS: [Word] = [("wrap", ["never", "always", "above"]), ("move_keys", ["pressed", "repeated"]),
                                    ("move_sound", ["when_moved", "always"]), ("order", ["one_action", "every_key"])]

   /// The menu's settings in the order of the engine's structure.
   static let MENU_ORDER = ["option_x", "cursor_x", "top", "row_height", "cursor_width", "cursor_height", "cursor",
                            "wrap", "wrap_above", "input_delay", "move_keys", "move_sound", "order", "cancel_keys",
                            "sound_move", "sound_choose", "sound_cancel", "sound_open", "arrow_sprite", "arrow_up",
                            "arrow_down", "arrow_amplitude", "arrow_speed"]

   /// The keys that can close a menu, by the number of their bit.
   static let KEYS = ["A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L", "X", "Y"]

   /// What the engine takes for window settings a style leaves out.
   static let WINDOW_DEFAULTS = ["bg": 0, "first_tile": 0, "palette_bank": 0, "x": 0, "y": 0, "width": 0, "height": 0,
                                 "left": 0, "top": 0, "lines": 1, "ink": 1, "shadow": 2, "background": 0,
                                 "frames_per_char": 1, "scroll_speed": 1, "char_delay": 0, "lead_frames": 0]
}
