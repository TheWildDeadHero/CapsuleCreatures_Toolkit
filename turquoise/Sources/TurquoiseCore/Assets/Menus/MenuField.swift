/// One setting of a text box style's menu.
struct MenuField
{
   /// What a setting holds.
   enum Content
   {
      case number(ClosedRange<Int>)

      /// One of some words.
      case word([String])

      /// The keys that close the menu.
      case keys

      /// The key of a sprite.
      case sprite
   }

   /// Its name in the manifest.
   let key: String

   /// What the editor calls it, and what it says about it.
   let label: String
   let tip: String
   let content: Content

   /// What the engine takes when it is left out.
   let missing: Json

   private init(_ key: String, _ label: String, _ tip: String, missing: Json = 0)
   {
      (self.key, self.label, self.tip) = (key, label, tip)

      if let range = TextBoxRules.MENU.first(where: { $0.key == key })?.range
      {
         (content, self.missing) = (.number(range), missing)
      }
      else if let words = TextBoxRules.MENU_WORDS.first(where: { $0.key == key })?.words
      {
         (content, self.missing) = (.word(words), .string(words[0]))
      }
      else
      {
         (content, self.missing) = (key == MenuStyles.CANCEL_KEYS ? .keys : .sprite, missing)
      }
   }

   /// Every setting, in the order of the engine's structure.
   static let ALL =
   [
      MenuField("option_x", "Option column", "Pixels from the window's left edge to an option's text"),
      MenuField("cursor_x", "Cursor column", "Pixels from the window's left edge to the cursor"),
      MenuField("top", "First row", "Pixels from the window's top edge to the first row"),
      MenuField("row_height", "Row height", "Pixels from a row to the next"),
      MenuField("cursor_width", "Cleared across", "The width of what is cleared where the cursor was"),
      MenuField("cursor_height", "Cleared down", "The height of what is cleared where the cursor was"),
      MenuField("cursor", "Cursor glyph", "The code of the cursor's glyph in the window's font", missing: .null),
      MenuField("wrap", "Wrap around", "Whether the cursor goes from the last option to the first: never, always, or " +
                "above a number of options"),
      MenuField("wrap_above", "Wrap above", "The cursor wraps around when there are more options than this"),
      MenuField("input_delay", "Frames before keys", "Display frames after opening before keys count"),
      MenuField("move_keys", "Moves on", "Whether only a press moves the cursor, or a held key too"),
      MenuField("move_sound", "Move sound", "Whether the sound plays only when the cursor moved, or always"),
      MenuField("order", "Keys in a frame", "Whether one key counts in a display frame, or every key"),
      MenuField(MenuStyles.CANCEL_KEYS, "Closing keys", "The keys that close the menu without a choice",
                missing: ["B"]),
      MenuField("sound_move", "Sound of a move", "The number of the sound when the cursor moves; 0: none"),
      MenuField("sound_choose", "Sound of a choice", "The number of the sound when an option is chosen; 0: none"),
      MenuField("sound_cancel", "Sound of closing", "The number of the sound when the menu is closed; 0: none"),
      MenuField("sound_open", "Sound of opening", "The number of the sound when a list opens; 0: none"),
      MenuField(MenuStyles.ARROW_SPRITE, "Arrow sprite", "The sprite of a list's scroll arrows (sprite:NAME)",
                missing: .null),
      MenuField("arrow_up", "Up arrow", "The number of the sprite's animation for the up arrow"),
      MenuField("arrow_down", "Down arrow", "The number of the sprite's animation for the down arrow"),
      MenuField("arrow_amplitude", "Bounce", "Pixels the arrows move away from their place"),
      MenuField("arrow_speed", "Bounce speed", "How far a bounce goes in a display frame; 256 is a whole one"),
   ]

   static func find(_ key: String) -> MenuField? { ALL.first { $0.key == key } }

   /// The setting in a style, or what the engine takes without it.
   func value(in style: JsonObject) -> Json { style.child(MenuStyles.MENU)?.get(key, missing: missing) ?? missing }
}
