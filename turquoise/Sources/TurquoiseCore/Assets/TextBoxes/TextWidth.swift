/// Measures a line as the engine's text windows and menus do.
struct TextWidth
{
   private let font: CompiledFont
   private let placeholders: [Int: [Int]]

   /// The least a glyph counts, once the text has set one.
   private var least = 0

   /// The width of a text's first line in pixels, with the text of its placeholders.
   static func line(_ codes: [Int], _ font: CompiledFont, placeholders: [Int: [Int]] = [:]) -> Int
   {
      var measure = TextWidth(font: font, placeholders: placeholders)
      return measure.width(codes)
   }

   private init(font: CompiledFont, placeholders: [Int: [Int]])
   {
      self.font = font
      self.placeholders = placeholders
   }

   private mutating func width(_ codes: [Int]) -> Int
   {
      var width = 0

      for item in TextCodes.items(codes)
      {
         let codes = Array(item.codes)

         switch codes[0]
         {
            case TextFormat.NEWLINE, TextFormat.PAGE_BREAK:
               return width

            case TextFormat.PLACEHOLDER:
               if codes.count > 1, codes[1] >= TextFormat.FIRST_FIELD_ARGUMENT
               {
                  width += self.width(placeholders[codes[1]] ?? [])
               }

            case TextFormat.CONTROL:
               control(codes, &width)

            default:
               width += least > 0 && font.codes.contains(codes[0]) ? max(font.width(codes[0]), least)
                                                                   : font.advance(codes[0])
         }
      }

      return width
   }

   private mutating func control(_ codes: [Int], _ width: inout Int)
   {
      guard codes.count > TextCodes.PLACEHOLDER_LENGTH else
      {
         return
      }

      let value = codes[TextCodes.PLACEHOLDER_LENGTH]

      switch TextFormat.CONTROL_CODES.first(where: { $0.value.code == codes[1] })?.key
      {
         case "clear": width += value
         case "skip_to": width = value
         case "clear_to": width = max(width, value)
         case "min_spacing": least = value
         default: break
      }
   }
}
