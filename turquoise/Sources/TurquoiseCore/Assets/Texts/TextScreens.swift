/// What a text window does along a line.
enum TextItem: Equatable
{
   case glyph(Int)

   /// Another palette entry for the letters, their shadow or the background.
   case ink(Int), shadow(Int), background(Int)

   /// The pen to a pixel from the text's start, or the line to one below it.
   case across(Int), down(Int)

   /// Clears so many pixels at the pen, or up to a pixel of the line.
   case clear(Int), clear_to(Int)

   /// The least a glyph moves the pen; 0: no least.
   case spacing(Int)

   /// Whether the window keeps it when the line is gone.
   var is_kept: Bool
   {
      switch self
      {
         case .ink, .shadow, .background, .spacing:
            return true

         default:
            return false
      }
   }
}

/// Splits a text into what a window shows each time it waits, as the engine types it.
struct TextScreens
{
   typealias Line = [TextItem]

   private(set) var screens: [[Line]] = []
   private var shown: [Line] = [[]]
   private let lines: Int

   /// - Parameters:
   ///   - lines: the lines the window holds.
   ///   - placeholders: the codes shown for each placeholder, by its argument.
   init(_ codes: [Int], lines: Int, placeholders: [Int: [Int]] = [:])
   {
      self.lines = max(1, lines)

      for item in TextCodes.items(codes)
      {
         let code = item.codes[item.start]

         switch code
         {
            case TextFormat.NEWLINE:
               next_line()

            case TextFormat.PAGE_BREAK:
               keep()
               restart()

            case TextFormat.PROMPT:
               keep()

            case TextFormat.PLACEHOLDER where item.codes.count > 1:
               add((placeholders[item.codes[item.start + 1]] ?? []).map(TextItem.glyph))

            case TextFormat.CONTROL:
               control(Array(item.codes.dropFirst()))

            default:
               add([.glyph(code)])
         }
      }

      keep()
   }

   private mutating func add(_ items: [TextItem]) { shown[shown.count - 1] += items }

   private mutating func keep() { screens.append(shown) }

   /// Goes to the next line; a full window shows what it has first, then scrolls up.
   private mutating func next_line()
   {
      if shown.count == lines
      {
         keep()
         let kept = shown.removeFirst().filter(\.is_kept)

         if shown.isEmpty
         {
            // A window of one line: what it keeps goes to the new one.
            shown = [kept]
            return
         }

         shown[0] = kept + shown[0]
      }

      shown.append([])
   }

   /// Clears the window and starts at the text's start again.
   private mutating func restart() { shown = [shown.joined().filter(\.is_kept)] }

   private mutating func control(_ codes: [Int])
   {
      let name = TextFormat.CONTROL_CODES.first { $0.value.code == codes.first }?.key
      let arguments = codes.dropFirst()

      switch (name, arguments.first)
      {
         case ("fill", _):
            restart()

         case ("scroll", _):
            keep()
            next_line()

         case ("wait_button", _):
            keep()

         case ("colors", let ink?) where arguments.count > 2:
            add([.ink(ink), .background(arguments[arguments.startIndex + 1]),
                 .shadow(arguments[arguments.startIndex + 2])])

         case (_, let value?):
            add([TextScreens.item(name, value)].compactMap { $0 })

         default:
            break
      }
   }

   private static func item(_ name: String?, _ value: Int) -> TextItem?
   {
      switch name
      {
         case "color": return .ink(value)
         case "highlight": return .background(value)
         case "shadow": return .shadow(value)
         case "shift_right", "skip_to": return .across(value)
         case "shift_down": return .down(value)
         case "clear": return .clear(value)
         case "clear_to": return .clear_to(value)
         case "min_spacing": return .spacing(value)
         default: return nil
      }
   }
}
