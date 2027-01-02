/// The entries of a tile map: a tile number, its flips and its palette bank in one number.
enum ScreenEntry
{
   static let TILE_MASK = 0x3FF
   static let FLIP_MASK = Tile.FLIP_H | Tile.FLIP_V
   static let BANK_SHIFT = 12
   static let MAX_TILE = TILE_MASK
   static let MAX_BANK = 15

   /// Highest tile number of an affine map's entry, which holds nothing else.
   static let MAX_AFFINE = ScreenCompiler.MAX_AFFINE_ENTRY

   private static let FLIP_WORDS = ["h": Tile.FLIP_H, "v": Tile.FLIP_V, "hv": FLIP_MASK, "vh": FLIP_MASK]

   /// Makes an entry of a map that is no affine one.
   static func make(_ tile: Int, bank: Int = 0, flips: Int = 0) throws -> Int
   {
      guard (0...MAX_TILE).contains(tile), (0...MAX_BANK).contains(bank) else
      {
         throw DocumentError("tile 0-\(MAX_TILE), bank 0-\(MAX_BANK)")
      }

      return tile | flips | bank << BANK_SHIFT
   }

   static func tile(_ entry: Int) -> Int { entry & TILE_MASK }
   static func bank(_ entry: Int) -> Int { entry >> BANK_SHIFT }
   static func flips(_ entry: Int) -> Int { entry & FLIP_MASK }

   /// An entry in words: "t12 p3 h" is tile 12 of bank 3, flipped left to right.
   static func text(_ entry: Int, is_affine: Bool = false) -> String
   {
      if is_affine
      {
         return "t\(entry)"
      }

      let marks = (entry & Tile.FLIP_H != 0 ? "h" : "") + (entry & Tile.FLIP_V != 0 ? "v" : "")
      return "t\(tile(entry)) p\(bank(entry))" + (marks.isEmpty ? "" : " " + marks)
   }

   /// Reads an entry from such words, in any order and each optional, or from a number.
   static func parse(_ text: String, is_affine: Bool = false) throws -> Int
   {
      if let number = PythonNumber.parse(text)
      {
         return number
      }

      var (tile, bank, flips) = (0, 0, 0)

      for word in text.lowercased().split(whereSeparator: \.isWhitespace).map(String.init)
      {
         let number = word.dropFirst().allSatisfy(\.isNumber) ? Int(word.dropFirst()) : nil

         if let marks = FLIP_WORDS[word]
         {
            flips = marks
         }
         else if word.hasPrefix("t"), let number
         {
            tile = number
         }
         else if word.hasPrefix("p"), let number
         {
            bank = number
         }
         else
         {
            throw DocumentError("\(JsonText.repr(text)): an entry is 't12 p3 h' (tile, bank, h / v / hv) or a number")
         }
      }

      guard is_affine else
      {
         return try make(tile, bank: bank, flips: flips)
      }

      guard bank == 0, flips == 0, (0...MAX_AFFINE).contains(tile) else
      {
         throw DocumentError("an affine map's entry is a tile 0-\(MAX_AFFINE)")
      }

      return tile
   }
}
