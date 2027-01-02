/// Neighboring keys that play the same voice of a set.
public struct KeyRange: Equatable
{
   /// The first key.
   public let first: Int

   /// The last key.
   public var last: Int

   /// The voice's number in the set.
   public let entry: Int
}

/// Keymaps, which choose a voice for each key, and waves.
public enum Keymaps
{
   private static let HEX_RADIX = 16

   /// A keymap's ranges of keys.
   public static func ranges(_ entries: JsonArray) -> [KeyRange]
   {
      var found: [KeyRange] = []

      for (key, value) in entries.items.enumerated()
      {
         let entry = value.counted ?? 0

         if found.last?.entry == entry
         {
            found[found.count - 1].last = key
         }
         else
         {
            found.append(KeyRange(first: key, last: key, entry: entry))
         }
      }

      return found
   }

   /// Adds a keymap with the same voice on every key and gives its key.
   @discardableResult
   public static func add(_ document: Document, _ name: String, entry: Int = 0) throws -> String
   {
      let entries = JsonArray(repeating: .int(entry), count: AudioFormat.KEYS)
      return try AudioManifest.add(document, "keymap", name, [("entries", .array(entries))])
   }

   /// Chooses the voice of a range of keys.
   public static func set_range(_ document: Document, _ keymap: String, first: Int, last: Int, entry: Int) throws
   {
      if first < 0 || last < first || last > AudioFormat.KEY_MAX
      {
         throw DocumentError("keys \(first)-\(last): keys are 0-\(AudioFormat.KEY_MAX), first <= last")
      }

      guard 0...AudioFormat.BYTE_MAX ~= entry else
      {
         throw DocumentError("entry \(entry): 0-\(AudioFormat.BYTE_MAX)")
      }

      let changed = try AudioManifest.entry(document, keymap)
      let keys = "\(SongCommands.key_name(first))-\(SongCommands.key_name(last))"
      try AudioManifest.edit(document, "Keys \(keys) of \(keymap)") {
         let entries = changed.array_or_new("entries")

         for key in first...last where key < entries.count
         {
            entries[key] = .int(entry)
         }
      }
   }

   /// What a split voice plays: its ranges of keys with the voice of each.
   public static func split(_ document: Document,
                            _ voice: JsonObject) throws -> [(keys: KeyRange, voice: JsonObject?)]
   {
      let keymap = try AudioManifest.entry(document, voice.text("keymap") ?? "")
      return try ranges(keymap.array("entries") ?? JsonArray()).map {
         ($0, try InstrumentSets.voice(document, voice.text("instruments") ?? "", $0.entry))
      }
   }

   /// A wave's levels, from its text; -1 for what is no level.
   public static func levels(_ text: String) -> [Int]
   {
      return text.map { $0.isASCII ? $0.hexDigitValue ?? -1 : -1 }
   }

   /// Adds a wave and gives its key.
   @discardableResult
   public static func add_wave(_ document: Document, _ name: String, _ levels: [Int]) throws -> String
   {
      let key = AudioManifest.full_key(name, "wave")
      try AudioManifest.check_new_key(document, key, "wave")

      guard levels.count == AudioFormat.WAVE_LEVELS,
            levels.allSatisfy({ 0...AudioFormat.WAVE_LEVEL_MAX ~= $0 }) else
      {
         throw DocumentError("a wave has \(AudioFormat.WAVE_LEVELS) levels 0-\(AudioFormat.WAVE_LEVEL_MAX)")
      }

      let digits = levels.map { String($0, radix: HEX_RADIX, uppercase: true) }.joined()
      return try AudioManifest.add(document, "wave", key, [("data", .string(digits))])
   }
}
