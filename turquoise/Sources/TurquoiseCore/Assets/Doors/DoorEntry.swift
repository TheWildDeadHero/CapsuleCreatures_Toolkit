/// The words of a map entry in a door: "t3 p1 hv" is the door's own tile 3 with palette bank 1, flipped both ways;
/// anything else is the entry's number.
enum DoorEntry
{
   /// What an entry that can't be read is shown as.
   static let UNREADABLE = "?"

   private static let TILE = "tile"
   private static let PALETTE = "palette"
   private static let FLIP = "flip"
   private static let TILE_LETTER: Character = "t"
   private static let BANK_LETTER: Character = "p"

   /// An entry in words.
   static func text(_ entry: Json) -> String
   {
      if let fields = entry.object
      {
         let bank = fields[PALETTE].is_truthy ? " \(BANK_LETTER)\(fields[PALETTE].words)" : ""
         let flip = fields[FLIP].is_truthy ? " \(fields[FLIP].words)" : ""
         return "\(TILE_LETTER)\(fields.get(TILE, missing: 0).words)\(bank)\(flip)"
      }

      return entry.integer.map { HexText.of($0) } ?? UNREADABLE
   }

   /// Reads what `text` writes.
   static func parse(_ text: String) throws -> Json
   {
      let words = text.lowercased().split(whereSeparator: \.isWhitespace).map(String.init)

      guard let first = words.first else
      {
         throw DocumentError("an entry is tK [pB] [h|v|hv], or a map entry")
      }

      if let tile = number(after: TILE_LETTER, first)
      {
         let entry = JsonObject([(TILE, .int(tile))])

         for word in words.dropFirst()
         {
            if let bank = number(after: BANK_LETTER, word)
            {
               entry[PALETTE] = .int(bank)
            }
            else if !word.isEmpty, DoorCompiler.FLIPS.contains(where: { $0.word == word })
            {
               entry[FLIP] = .string(word)
            }
            else
            {
               throw DocumentError("\(JsonText.repr(word)): an entry's words are tK, pB and h, v or hv")
            }
         }

         return .object(entry)
      }

      guard let entry = PythonNumber.parse(first) else
      {
         throw DocumentError("\(JsonText.repr(text)) is not an entry (tK [pB] [h|v|hv], or a map entry)")
      }

      return .int(entry)
   }

   private static func number(after letter: Character, _ word: String) -> Int?
   {
      let digits = word.dropFirst()
      return word.first == letter && digits.allSatisfy { $0.isASCII && $0.isNumber } ? Int(digits) : nil
   }

   /// An entry as the manifest keeps it: the first bank and no flip are left out.
   static func stored(_ entry: Json) -> Json
   {
      guard let fields = entry.object?.copy() else
      {
         return entry
      }

      if fields[PALETTE] == 0
      {
         fields.remove(PALETTE)
      }

      if !fields[FLIP].is_truthy
      {
         fields.remove(FLIP)
      }

      return .object(fields)
   }
}
