/// Reads an asset's values with the checks and words of the engine's asset compiler.
enum AssetValues
{
   private static let IMAGE_PATHS = "image paths are relative, with '/' separators"

   /// The word for the item a script holds, and the key it stands for.
   private static let ITEM = "$item"
   private static let ITEM_KEY = 0xFFFF_FFFF

   /// Entries of a 4bpp palette.
   static let PALETTE_ENTRIES = Quantizer.MAX_COLORS + 1

   private static let CHANNEL_BITS = 5
   private static let CHANNEL_MASK = 31

   /// A whole number inside a range; nil for anything else, true and false too.
   static func strict(_ value: Json, _ range: ClosedRange<Int>) -> Int?
   {
      return value.integer.flatMap { range.contains($0) ? $0 : nil }
   }

   /// A whole number inside a range, true counting as 1; nil for anything else.
   static func loose(_ value: Json, _ range: ClosedRange<Int>) -> Int?
   {
      return strict(value.flag.map { .int($0 ? 1 : 0) } ?? value, range)
   }

   /// A list of whole numbers inside a range, or nil. The count is checked when one is given.
   static func numbers(_ value: Json, _ range: ClosedRange<Int>, count: Int? = nil) -> [Int]?
   {
      guard let items = value.array?.items, count == nil || items.count == count else
      {
         return nil
      }

      let read = items.compactMap { strict($0, range) }
      return read.count == items.count ? read : nil
   }

   /// A list of an asset, or one to use when the asset has none. Anything but a list is refused.
   static func list(_ from: JsonObject, _ key: String, _ where_: String, missing: Json = []) throws -> [Json]
   {
      guard let found = from.get(key, missing: missing).array else
      {
         throw ManifestError("\(where_): \(key) is a list")
      }

      return found.items
   }

   /// The key of an asset another one names ("song:door").
   static func key(_ value: Json, _ where_: String) throws -> Int
   {
      if value.text == ITEM
      {
         return ITEM_KEY
      }

      guard let text = value.text, let colon = text.firstIndex(of: ":") else
      {
         throw ManifestError("\(where_): asset reference must be 'namespace:NAME', got \(JsonText.repr(value))")
      }

      return Int(try Manifests.asset_key(String(text[..<colon]), String(text[text.index(after: colon)...]), where_))
   }

   /// Whether a path is relative and has no backslashes, as manifests write them.
   static func is_relative(_ path: String) -> Bool
   {
      return !path.isEmpty && !Manifests.is_absolute(path) && !path.contains("\\")
   }

   /// A path as a manifest writes it: with "/", and without empty and "." parts. Nil for an empty or absolute one.
   static func tidy_path(_ text: String) -> String?
   {
      let path = text.trimmed.replacingOccurrences(of: "\\", with: "/")
      let parts = path.split(separator: "/").filter { $0 != "." }
      return path.isEmpty || Manifests.is_absolute(path) ? nil : parts.isEmpty ? "." : parts.joined(separator: "/")
   }

   /// The full path of a file an asset names.
   /// - Parameter rule: what the message says of a path that breaks the rule.
   static func file(_ value: Json, in folder: String, _ where_: String, rule: String = IMAGE_PATHS) throws -> String
   {
      guard let path = value.text, is_relative(path) else
      {
         throw ManifestError("\(where_): \(rule): \(JsonText.repr(value))")
      }

      return Files.join(folder, path)
   }

   /// Runs work whose refusals don't say which asset they are about.
   static func placed<Value>(_ where_: String, _ work: () throws -> Value) throws -> Value
   {
      do
      {
         return try work()
      }
      catch let error as MessageError
      {
         throw ManifestError("\(where_): \(error.message)")
      }
   }

   /// An asset's palette: a list of 1 to 15 colors, or the name of one of the manifest's palettes.
   /// - Returns: 16 colors as BGR555; entry 0 is transparent.
   static func palette(_ value: Json, _ named: JsonObject, _ where_: String) throws -> [Int]
   {
      var spec = value

      if let name = value.text
      {
         guard named.has(name) else
         {
            throw ManifestError("\(where_): unknown palette \(JsonText.repr(value))")
         }

         spec = named[name]
      }

      guard let colors = spec.array?.items, (1...Quantizer.MAX_COLORS).contains(colors.count) else
      {
         throw ManifestError("\(where_): palette needs 1-15 colors (entries 1-15)")
      }

      return palette_entries(try colors.map { try Color5(manifest: $0, where_) })
   }

   /// A palette's 16 entries from the colors of entries 1 on.
   static func palette_entries(_ colors: [Color5]) -> [Int]
   {
      let used = [0] + colors.map(\.bgr555)
      return used + Array(repeating: 0, count: PALETTE_ENTRIES - used.count)
   }

   /// A BGR555 number as a color.
   static func color(_ entry: Int) -> Color5
   {
      return Color5(entry & CHANNEL_MASK, entry >> CHANNEL_BITS & CHANNEL_MASK,
                    entry >> (CHANNEL_BITS + CHANNEL_BITS) & CHANNEL_MASK)
   }

   /// Draws a list of shapes on a filled picture.
   static func draw(_ w: Int, _ h: Int, fill: Int = 0, _ shapes: [Json], color_count: Int,
                    _ where_: String) throws -> IndexedImage
   {
      var canvas = ShapeCanvas(w: w, h: h, fill: UInt8(fill))

      for (i, shape) in shapes.enumerated()
      {
         try canvas.draw(shape, color_count: color_count, "\(where_) shape \(i)")
      }

      return canvas.image
   }
}
