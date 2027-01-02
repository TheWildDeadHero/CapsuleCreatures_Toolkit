/// Reads and changes the menus of text box styles. Run the changes inside an edit of the manifest.
enum MenuStyles
{
   static let MENU = "menu"
   static let CANCEL_KEYS = "cancel_keys"
   static let ARROW_SPRITE = "arrow_sprite"
   private static let SPRITE_PREFIX = "sprite:"

   static func has_menu(_ style: JsonObject) -> Bool { style.child(MENU) != nil }

   /// A number of a menu, or a word as its place among the words. No cursor glyph is the end code.
   static func number(_ style: JsonObject, _ key: String) -> Int
   {
      guard let field = MenuField.find(key) else
      {
         return 0
      }

      let value = field.value(in: style)

      if case .word(let words) = field.content
      {
         return value.text.flatMap { words.firstIndex(of: $0) } ?? 0
      }

      return value.integer ?? (key == "cursor" ? TextFormat.END : 0)
   }

   /// The keys that close a style's menu.
   static func cancel_keys(_ style: JsonObject) -> [String]
   {
      return MenuField.find(CANCEL_KEYS)?.value(in: style).array?.texts ?? []
   }

   /// Gives a style a menu with the engine's own settings, or takes it away.
   static func set_menu(_ project: AssetProject, _ key: String, _ has: Bool) throws
   {
      let style = try TextBoxStyles.find(project, key)

      if has
      {
         _ = style.child_or_new(MENU)
      }
      else
      {
         style.remove(MENU)
      }
   }

   /// Sets one setting of a menu.
   /// - Parameter value: null leaves the setting out.
   static func set(_ project: AssetProject, _ key: String, _ field: MenuField, _ value: Json) throws
   {
      let menu = try TextBoxStyles.find(project, key).child_or_new(MENU)

      guard !value.is_null else
      {
         menu.remove(field.key)
         return
      }

      menu[field.key] = try checked(value, field)
   }

   private static func checked(_ value: Json, _ field: MenuField) throws -> Json
   {
      switch field.content
      {
         case .number(let range):
            guard AssetValues.strict(value, range) != nil else
            {
               throw DocumentError("menu \(field.key) is \(range.lowerBound)-\(range.upperBound)")
            }

         case .word(let words):
            guard value.text.map(words.contains) == true else
            {
               throw DocumentError("menu \(field.key) is one of \(words.joined(separator: ", "))")
            }

         case .keys:
            guard let keys = value.array?.items.map(\.text), keys.allSatisfy(TextBoxRules.KEYS.map { $0 }.contains) else
            {
               throw DocumentError("menu \(field.key) lists keys of \(TextBoxRules.KEYS.joined(separator: ", "))")
            }

            return .strings(TextBoxRules.KEYS.filter(keys.contains))

         case .sprite:
            guard value.text?.hasPrefix(SPRITE_PREFIX) == true else
            {
               throw DocumentError("menu \(field.key) names a sprite asset (sprite:NAME)")
            }
      }

      return value
   }

   /// What a style's menu would draw wrongly.
   static func problems(_ style: JsonObject, _ font: CompiledFont?) -> [String]
   {
      let cursor = number(style, "cursor")

      guard has_menu(style), cursor != TextFormat.END else
      {
         return []
      }

      var problems: [String] = []
      let (left, width) = (number(style, "cursor_x"), number(style, "cursor_width"))
      let options = number(style, "option_x")

      if let font, font.advance(cursor) == 0
      {
         problems.append("\(TextBoxCheck.WARNING)the menu's cursor glyph \(cursor) is not in the window's font " +
                         "(nothing is drawn)")
      }

      if width > 0, left + width > options
      {
         problems.append("\(TextBoxCheck.WARNING)a cursor move clears \(width) pixels from \(left), into the options " +
                         "at \(options)")
      }

      return problems
   }
}
