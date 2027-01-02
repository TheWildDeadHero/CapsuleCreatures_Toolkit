/// The boxes creatures are kept in (the engine's tools/battlec/storage.py).
public struct BattleStorage
{
   public static let STORAGE_KEY = "storage"

   /// Stands for a box's number in a name.
   public static let NUMBER_PLACEHOLDER = "{n}"

   public static let DEFAULT_NAMES = "Box {n}"

   /// Longest box name, in characters.
   public static let MAX_NAME_CHARS = 16

   private static let KEYS: Set = ["box_count", "box_size", "names"]
   private static let BYTE_BITS = 8

   public private(set) var box_count = 0
   public private(set) var box_size = 0
   public private(set) var slots = 0

   /// Bytes of a kept record, and of all.
   public let record_bytes: Int
   public private(set) var bytes = 0

   public private(set) var names: [String] = []
   public private(set) var name_codes: [[Int]] = []

   /// Bytes that say which slots are taken.
   public var used_bytes: Int { (slots + BattleStorage.BYTE_BITS - 1) / BattleStorage.BYTE_BITS }

   /// Reads the section; null is a game without boxes.
   init(_ value: Json, _ layout: RecordLayout, _ platform: BattlePlatform, _ where_: String,
        _ texts: BattleTexts) throws
   {
      record_bytes = layout.box_bytes

      guard !value.is_null else
      {
         return
      }

      let place = "\(where_): \(BattleStorage.STORAGE_KEY)"
      let given = try BattleChecks.keys(value, BattleStorage.KEYS, place)
      box_count = try BattleChecks.integer(given["box_count"], 1, platform.max_boxes, "\(place).box_count")
      box_size = try BattleChecks.integer(given["box_size"], 1, platform.max_box_slots, "\(place).box_size")
      slots = box_count * box_size
      bytes = slots * record_bytes

      guard slots <= platform.max_box_slots else
      {
         throw ManifestError("\(place): \(box_count) boxes of \(box_size) slots are \(slots) slots; this platform " +
                             "holds \(platform.max_box_slots) (max_box_slots)")
      }

      guard bytes <= platform.max_storage_bytes else
      {
         throw ManifestError("\(place): \(slots) records of \(record_bytes) bytes are \(bytes) bytes; this platform " +
                             "holds \(platform.max_storage_bytes) (max_storage_bytes)")
      }

      names = try BattleStorage.names(given.get("names", missing: .string(BattleStorage.DEFAULT_NAMES)), box_count,
                                      place)
      name_codes = try names.enumerated().map { try texts.text(.string($1), "\(place).names[\($0)]") }
   }

   private static func names(_ value: Json, _ count: Int, _ where_: String) throws -> [String]
   {
      let listed = value.text.map { pattern in
         (1...count).map { pattern.replacing(NUMBER_PLACEHOLDER, with: String($0)) }
      }

      let names = listed ?? value.array?.texts ?? []

      guard names.count == count, listed != nil || value.array?.count == count else
      {
         throw ManifestError("\(where_).names: a list of \(count) names, or one name with \(NUMBER_PLACEHOLDER)")
      }

      if let (index, name) = names.enumerated().first(where: {
         !(1...MAX_NAME_CHARS).contains($1.unicodeScalars.count)
      })
      {
         throw ManifestError("\(where_).names[\(index)]: 1 to \(MAX_NAME_CHARS) letters, got \(JsonText.repr(name))")
      }

      return names
   }
}
