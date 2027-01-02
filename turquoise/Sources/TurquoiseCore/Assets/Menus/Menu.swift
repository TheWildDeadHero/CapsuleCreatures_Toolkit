/// A menu in a text window, run as the engine runs it.
final class Menu
{
   /// What a menu shows.
   struct Options
   {
      /// The options' codes.
      var items: [[Int]]

      /// The option the cursor starts on.
      var cursor = 0

      /// Whether the closing keys close it.
      var cancel = true

      /// More than one: a grid, with pixels for each column.
      var columns = 1
      var option_width = 0

      /// Rows a list shows; 0: every option.
      var shown = 0
   }

   /// How a menu ends.
   enum Answer: Equatable
   {
      case chose(Int), closed
   }

   /// Sounds a menu plays.
   enum Sound: String
   {
      case open, move, choose, cancel
   }

   private enum Move
   {
      case none, cursor, scrolled
   }

   private enum Direction: String
   {
      case UP, DOWN, LEFT, RIGHT

      var step: (x: Int, y: Int)
      {
         switch self
         {
            case .UP: return (0, -1)
            case .DOWN: return (0, 1)
            case .LEFT: return (-1, 0)
            case .RIGHT: return (1, 0)
         }
      }
   }

   /// Most options of a menu.
   private static let MAX_ITEMS = 64

   /// The places of words the menu asks for.
   private static let ALWAYS = 1
   private static let ABOVE = 2
   private static let REPEATED = 1
   private static let EVERY_KEY = 1

   private let window: TextWindow
   private let style: JsonObject
   private let on_sound: (Sound, Int) -> Void
   private let items: [[Int]]
   private let columns: Int
   private let rows: Int
   private let option_width: Int
   private let cancel: Bool
   private let wraps: Bool
   private let cancel_bits: Int
   private var delay: Int

   /// Rows shown at once.
   let shown: Int

   /// The option under the cursor, and the first one shown.
   private(set) var cursor: Int
   private(set) var scroll = 0

   /// Opens a menu: its options and the cursor are drawn.
   /// - Parameter sound: called with each sound and its number.
   init(_ window: TextWindow, _ style: JsonObject, _ options: Options, sound: @escaping (Sound, Int) -> Void)
   {
      func number(_ key: String) -> Int { MenuStyles.number(style, key) }

      (self.window, self.style, on_sound) = (window, style, sound)
      items = Array(options.items.prefix(Menu.MAX_ITEMS))
      let count = items.count
      columns = max(options.columns, 1)
      rows = count / columns
      option_width = columns > 1 ? options.option_width : 0
      shown = columns == 1 && options.shown > 0 && options.shown < count ? options.shown : count
      let is_list = columns == 1 && shown < count
      cursor = options.cursor < (is_list ? shown : count) ? options.cursor : 0
      delay = number("input_delay")
      cancel = options.cancel
      cancel_bits = MenuStyles.cancel_keys(style).map(KeyScript.bit).reduce(0, |)
      let wrap = number("wrap")
      wraps = columns == 1 && !is_list && (wrap == Menu.ALWAYS || wrap == Menu.ABOVE && count > number("wrap_above"))
      draw_items(clear: false)
      draw_cursor()

      if is_list
      {
         play(.open)
      }
   }

   private var count: Int { items.count }

   /// Whether it is a column that shows fewer options than it has.
   var is_list: Bool { columns == 1 && shown < count }

   /// The first option shown when the list is scrolled to its end.
   var last_scroll: Int { count - shown }

   private func number(_ key: String) -> Int { MenuStyles.number(style, key) }

   private func play(_ sound: Sound)
   {
      let number = number("sound_" + sound.rawValue)

      if number != 0
      {
         on_sound(sound, number)
      }
   }

   // -- drawing ------------------------------------------------------------------------------------------------------

   private func place(_ option: Int, _ left: String) -> Cell
   {
      let index = option - scroll
      return Cell(number(left) + index % columns * option_width, number("top") + index / columns * number("row_height"))
   }

   private var has_cursor: Bool { number("cursor") != TextFormat.END }

   private func draw_cursor()
   {
      if has_cursor
      {
         let at = place(cursor, "cursor_x")
         window.draw([number("cursor")], at.x, at.y)
      }
   }

   private func erase_cursor(_ option: Int)
   {
      if has_cursor
      {
         let at = place(option, "cursor_x")
         window.fill(at.x, at.y, number("cursor_width"), number("cursor_height"), window.settings.background)
      }
   }

   private func draw_items(clear: Bool)
   {
      if clear
      {
         window.fill(0, number("top"), window.width, window.height - number("top"), window.settings.background)
      }

      for option in scroll..<min(scroll + shown, count)
      {
         let at = place(option, "option_x")
         window.draw(items[option], at.x, at.y)
      }
   }

   // -- moving -------------------------------------------------------------------------------------------------------

   /// Moves a list by an option; the cursor stays near the middle of the rows while the list can scroll.
   private func list_step(_ is_down: Bool) -> Move
   {
      let row = cursor - scroll
      let half = shown / 2 + shown % 2

      guard is_down else
      {
         let stop = shown == 1 ? 0 : shown - half - 1

         if scroll == 0 || row > stop
         {
            cursor -= row == 0 ? 0 : 1
            return row == 0 ? .none : .cursor
         }

         scroll -= 1
         cursor = scroll + stop
         return .scrolled
      }

      let stop = shown == 1 ? 0 : half

      if scroll == last_scroll || row < stop
      {
         cursor += row == shown - 1 ? 0 : 1
         return row == shown - 1 ? .none : .cursor
      }

      scroll += 1
      cursor = scroll + stop
      return .scrolled
   }

   private func step(_ is_down: Bool) -> Bool
   {
      let old = cursor

      if is_list
      {
         let moved = list_step(is_down)

         if moved == .scrolled
         {
            draw_items(clear: true)
            draw_cursor()
         }
         else if moved == .cursor
         {
            erase_cursor(old)
            draw_cursor()
         }

         return moved != .none
      }

      if is_down
      {
         cursor = cursor + 1 < count ? cursor + 1 : wraps ? 0 : cursor
      }
      else
      {
         cursor = cursor > 0 ? cursor - 1 : wraps ? count - 1 : cursor
      }

      erase_cursor(old)
      draw_cursor()
      return cursor != old
   }

   private func grid_step(_ x: Int, _ y: Int) -> Bool
   {
      let old = cursor
      let (column, row) = (cursor % columns, cursor / columns)
      var next = cursor
      next += (0..<columns).contains(column + x) ? x : 0
      next += (0..<rows).contains(row + y) ? columns * y : 0

      guard next < count else
      {
         return false
      }

      cursor = next
      erase_cursor(old)
      draw_cursor()
      return cursor != old
   }

   private func move(_ direction: Direction)
   {
      let (x, y) = direction.step
      let moved = columns > 1 ? grid_step(x, y) : step(y > 0)

      if moved || number("move_sound") == Menu.ALWAYS && !is_list
      {
         play(.move)
      }
   }

   private func acts(_ direction: Direction, _ keys: KeyPad.Keys) -> Bool
   {
      let down = number("move_keys") == Menu.REPEATED ? keys.repeated : keys.pressed
      return down & KeyScript.bit(direction.rawValue) != 0
   }

   /// Whether a key that ends the menu went down, and what it answers.
   private func ends(_ keys: KeyPad.Keys) -> (is_pressed: Bool, answer: Answer?)
   {
      if keys.pressed & KeyScript.bit("A") != 0
      {
         play(.choose)
         return (true, .chose(cursor))
      }

      guard keys.pressed & cancel_bits != 0 else
      {
         return (false, nil)
      }

      if cancel
      {
         play(.cancel)
      }

      return (true, cancel ? .closed : nil)
   }

   /// Runs one display frame.
   /// - Returns: the answer once the menu has one.
   func update(_ keys: KeyPad.Keys) -> Answer?
   {
      guard delay == 0 else
      {
         delay -= 1
         return nil
      }

      if number("order") == Menu.EVERY_KEY
      {
         [Direction.UP, .DOWN].filter { acts($0, keys) }.forEach(move)
         return ends(keys).answer
      }

      let end = ends(keys)

      if !end.is_pressed, let direction = (columns > 1 ? [.UP, .DOWN, .LEFT, .RIGHT] : [Direction.UP, .DOWN])
                                             .first(where: { acts($0, keys) })
      {
         move(direction)
      }

      return end.answer
   }
}
