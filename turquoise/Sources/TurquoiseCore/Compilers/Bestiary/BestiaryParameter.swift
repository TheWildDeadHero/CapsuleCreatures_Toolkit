/// A field every entry of a bestiary has, and the values it takes.
public struct BestiaryParameter
{
   /// The sizes a value may be stored in.
   private static let WIDTHS = [1, 2, 4]
   private static let BYTE_BITS = 8
   private static let BYTE_VALUES = 256
   private static let INDEX_BYTES = 2

   private static let KEY_PREFIX = "bestiary:"
   private static let HASH_BASIS: UInt32 = 0x811C9DC5
   private static let HASH_PRIME: UInt32 = 0x01000193

   public let name: String

   /// What its value is; of a list, what each of its items is.
   let kind: BestiaryFormat.ValueKind
   let is_list: Bool

   /// Whether play gives its values, which the save keeps.
   public let is_saved: Bool

   /// Bytes of one value.
   public private(set) var bytes: Int
   public private(set) var is_signed = false
   public private(set) var lowest = 0
   public private(set) var highest = 0
   public private(set) var choices: [String] = []
   public private(set) var flags: [String] = []

   /// Most items of a list, or characters of a text.
   private(set) var most = 0

   /// Its default as the manifest gives it.
   let given_default: Json

   /// What the save knows it by.
   public let key: UInt32

   static func save_key(_ name: String) -> UInt32
   {
      return (KEY_PREFIX + name).utf8.reduce(HASH_BASIS) { ($0 ^ UInt32($1)) &* HASH_PRIME }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Every parameter of a manifest.
   static func read(_ value: Json, _ file: String) throws -> [BestiaryParameter]
   {
      guard let listed = (value.is_null ? [] : value).array, listed.count <= BestiaryFormat.MAX_PARAMETERS else
      {
         throw ManifestError("\(file): parameters lists up to \(BestiaryFormat.MAX_PARAMETERS) parameters")
      }

      var names: Set<String> = []
      var keys: [UInt32: String] = [:]
      return try listed.items.enumerated().map { i, value in
         let made = try BestiaryParameter(value, "\(file): parameters[\(i)]", file, &names)

         if made.is_saved, let other = keys.updateValue(made.name, forKey: made.key)
         {
            throw ManifestError("\(file): parameter \(JsonText.repr(made.name)): its save key equals parameter " +
                                "\(JsonText.repr(other))'s; rename one")
         }

         return made
      }
   }

   private init(_ value: Json, _ place: String, _ file: String, _ names: inout Set<String>) throws
   {
      guard let given = value.object else
      {
         throw ManifestError("\(place): expected an object")
      }

      guard let word = given.text("kind"), BestiaryFormat.KINDS.contains(word) else
      {
         throw ManifestError("\(place): kind must be one of \(BestiaryFormat.KINDS.joined(separator: ", "))")
      }

      let own = BestiaryFormat.ValueKind(rawValue: word)
      let settings = own?.settings ?? BestiaryFormat.LIST_SETTINGS
      try BestiaryFormat.check_keys(value, Set(BestiaryFormat.PARAMETER_KEYS + settings), place)
      name = try BestiaryFormat.name(given, "name", place, &names)
      let at = "\(file): parameter \(JsonText.repr(name))"

      guard let storage = given.get("storage", missing: .string(BestiaryFormat.ROM)).text,
            BestiaryFormat.STORAGES.contains(storage) else
      {
         throw ManifestError("\(at): storage must be one of \(BestiaryFormat.STORAGES.joined(separator: ", "))")
      }

      is_saved = storage == BestiaryFormat.SAVE
      is_list = own == nil
      given_default = given["default"]
      key = BestiaryParameter.save_key(name)
      bytes = BestiaryParameter.INDEX_BYTES

      guard let kind = own ?? BestiaryParameter.item_kind(given["of"]) else
      {
         throw ManifestError("\(at): of names the items' kind: one of " +
                             BestiaryFormat.ITEM_KINDS.joined(separator: ", "))
      }

      self.kind = kind

      if is_saved, is_list || kind == .text
      {
         throw ManifestError("\(at): a \(is_list ? "list" : "text") is ROM data (storage \"rom\")")
      }

      if kind == .text
      {
         most = try BestiaryFormat.integer(given.get("max", missing: .int(BestiaryFormat.MAX_TEXT)), 1,
                                           BestiaryFormat.MAX_TEXT, "\(at) max")
         return
      }

      try read_rules(given, at)

      if is_list
      {
         most = try BestiaryFormat.integer(given.get("length", missing: .int(BestiaryFormat.MAX_LIST)), 1,
                                           BestiaryFormat.MAX_LIST, "\(at) length")
      }

      guard !is_saved || flags.count <= BestiaryFormat.MAX_SAVE_FLAGS else
      {
         throw ManifestError("\(at): a save parameter holds up to \(BestiaryFormat.MAX_SAVE_FLAGS) flags (a write " +
                             "keeps the value within the int32 range)")
      }
   }

   private static func item_kind(_ value: Json) -> BestiaryFormat.ValueKind?
   {
      return value.text.flatMap(BestiaryFormat.ValueKind.init).flatMap { $0 == .text ? nil : $0 }
   }

   /// What a value, or an item of a list, may be.
   private mutating func read_rules(_ given: JsonObject, _ where_: String) throws
   {
      switch kind
      {
         case .number:
            try read_range(given, where_)

         case .choice:
            choices = try BestiaryParameter.names(given["choices"], "choices", BestiaryFormat.MAX_CHOICES, where_)
            bytes = choices.count <= BestiaryParameter.BYTE_VALUES ? 1 : BestiaryParameter.INDEX_BYTES
            highest = choices.count - 1

         case .flags:
            flags = try BestiaryParameter.names(given["flags"], "flags", BestiaryFormat.MAX_FLAGS, where_)
            let all = (1 << flags.count) - 1
            bytes = BestiaryParameter.width(0, all)
            highest = min(all, BestiaryFormat.HIGHEST_NUMBER)

         case .species, .area, .text:
            highest = BestiaryFormat.NO_VALUE
      }
   }

   private mutating func read_range(_ given: JsonObject, _ where_: String) throws
   {
      let (low, high) = (BestiaryFormat.LOWEST_NUMBER, BestiaryFormat.HIGHEST_NUMBER)
      let own_bits = given["bits"].is_null ? nil
         : try BestiaryFormat.integer(given["bits"], 1, BestiaryFormat.MAX_NUMBER_BITS, "\(where_) bits")
      lowest = try BestiaryFormat.integer(given.get("min", missing: 0), low, high, "\(where_) min")
      let bits = own_bits ?? (given.has("max") ? BestiaryFormat.MAX_NUMBER_BITS : BestiaryFormat.DEFAULT_NUMBER_BITS)
      is_signed = lowest < 0
      let top = is_signed ? (1 << (bits - 1)) - 1 : (1 << bits) - 1
      let bottom = is_signed ? -(1 << (bits - 1)) : 0
      highest = try BestiaryFormat.integer(given.get("max", missing: .int(min(top, high))), lowest, high,
                                           "\(where_) max")

      guard lowest >= bottom, highest <= top else
      {
         throw ManifestError("\(where_): [\(lowest), \(highest)] does not fit \(bits) " +
                             "\(is_signed ? "signed " : "")bits")
      }

      bytes = BestiaryParameter.width(lowest, highest)
   }

   private static func names(_ value: Json, _ key: String, _ most: Int, _ where_: String) throws -> [String]
   {
      guard let listed = value.array, (1...most).contains(listed.count), listed.texts.count == listed.count,
            listed.texts.allSatisfy({ !$0.is_blank }), Set(listed.texts).count == listed.count else
      {
         throw ManifestError("\(where_): \(key) lists 1 to \(most) unique names")
      }

      return listed.texts
   }

   /// The bytes values of a range need.
   private static func width(_ lowest: Int, _ highest: Int) -> Int
   {
      return WIDTHS.first { width in
         let bits = width * BYTE_BITS
         return (lowest >= 0 && highest < 1 << bits) ||
                (lowest >= -(1 << (bits - 1)) && highest < 1 << (bits - 1))
      } ?? WIDTHS[WIDTHS.count - 1]
   }
}
