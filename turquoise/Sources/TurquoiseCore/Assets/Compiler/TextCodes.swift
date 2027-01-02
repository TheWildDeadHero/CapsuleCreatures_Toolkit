/// Walks a text's codes: escapes with their arguments count as one item.
enum TextCodes
{
   /// One item: its codes, and where it starts.
   typealias Item = (start: Int, codes: ArraySlice<Int>)

   /// Codes of a placeholder: the escape and its argument.
   static let PLACEHOLDER_LENGTH = 2

   /// Codes the item at a place has.
   static func length(_ codes: [Int], at place: Int) -> Int
   {
      switch codes[place]
      {
         case TextFormat.PLACEHOLDER:
            return PLACEHOLDER_LENGTH

         case TextFormat.CONTROL:
            let control = place + 1 < codes.count ? codes[place + 1] : TextFormat.END
            let found = TextFormat.CONTROL_CODES.values.first { $0.code == control }
            return PLACEHOLDER_LENGTH + (found?.widths.reduce(0, +) ?? 0)

         default:
            return 1
      }
   }

   /// The items before the end code.
   static func items(_ codes: [Int]) -> [Item]
   {
      var items: [Item] = []
      var place = 0

      while place < codes.count, codes[place] != TextFormat.END
      {
         let end = min(codes.count, place + length(codes, at: place))
         items.append((place, codes[place..<end]))
         place = end
      }

      return items
   }

   /// The glyph codes of a text, without escapes and their arguments.
   static func glyphs(_ codes: [Int]) -> [Int]
   {
      return items(codes).compactMap { $0.codes.first }.filter { $0 <= TextFormat.MAX_GLYPH_CODE }
   }

   /// Whether an item is a control.
   static func is_control(_ item: Item, _ name: String) -> Bool
   {
      return item.codes.first == TextFormat.CONTROL &&
             item.codes.dropFirst().first == TextFormat.CONTROL_CODES[name]?.code
   }
}
