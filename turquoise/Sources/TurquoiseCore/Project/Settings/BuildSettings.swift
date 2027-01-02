/// The settings a game gives the engine's build in the "build" object of its project manifest, with the checks the
/// build makes.
enum BuildSettings
{
   static let KEY = "build"
   static let WAIT_STATES = "gba_waitcnt"
   static let ARENA = "screen_arena_bytes"
   private static let BUDGETS = "memory_budgets"
   private static let OWNERS = "owners"

   /// The owner of what is in no namespace.
   private static let GLOBAL_OWNER = "(global)"
   private static let OWNER = Pattern(#"^[A-Za-z_]\w*(::[A-Za-z_]\w*)*$"#)

   private static let VBLANK_CYCLES = 68 * 1232
   private static let AUDIO_CYCLES = 16384

   /// Cost of the largest piece that is sent at once; the budget must be over four times as large.
   private static let PIECE_CYCLES = 64 + 4096 / 4 * 6
   private static let PIECES = 4
   private static let SLOTS = 4...128
   private static let ARENA_BYTES = 1024...192 * 1024
   private static let ARENA_DEFAULT = 32 * 1024
   private static let ARENA_STEP = 4
   private static let WAIT_DEFAULT = 0x4014
   private static let WORD = 0...0xFFFF
   private static let WAIT_RESERVED = 0xA000

   /// The memory regions a budget may name, with the bytes each has.
   private static let REGIONS = [("iwram", 32 * 1024), ("iwram_code", 32 * 1024), ("iwram_data", 32 * 1024),
                                 ("ewram", 256 * 1024)]

   /// Every setting, in the order they are shown.
   static let ALL = [
      BuildSetting("vram_must_land_slots", default: 32, SLOTS,
                   "VRAM queue: must-land ring slots (palettes, tilemap rows; all land at the next VBlank)",
                   is_power_of_two: true),
      BuildSetting("vram_streaming_slots", default: 64, SLOTS,
                   "VRAM queue: streaming ring slots (tiles and large loads, 4 KB pieces while the budget lasts)",
                   is_power_of_two: true),
      BuildSetting("vram_budget_cycles", default: VBLANK_CYCLES - AUDIO_CYCLES,
                   PIECES * (PIECE_CYCLES + 1)...VBLANK_CYCLES,
                   "VRAM queue: cycles of each VBlank for uploads (the rest is register and OAM copies and, later, " +
                   "the audio mix)"),
      BuildSetting(WAIT_STATES, default: WAIT_DEFAULT, WORD,
                   "GBA: WAITCNT at start-up (ROM and SRAM wait states, prefetch); the queue's cost table assumes " +
                   "the default ROM 3/1", is_hex: true, reserved_bits: WAIT_RESERVED),
      BuildSetting(ARENA, default: ARENA_DEFAULT, ARENA_BYTES,
                   "Screens: bytes of the screen arena (EWRAM on the GBA) the open screens borrow their buffers " +
                   "from; it holds the deepest chain of screens open at once (capsule/screen/arena.h)",
                         step: ARENA_STEP)]

   static func setting(_ key: String) -> BuildSetting? { ALL.first { $0.key == key } }

   private static var known: String { (ALL.map(\.key) + [BUDGETS]).joined(separator: ", ") }

   /// Checks a "build" object.
   /// - Returns: the values it gives, by their keys.
   static func parse(_ build: Json) throws -> [String: Int]
   {
      if build.is_null
      {
         return [:]
      }

      guard let build = build.object else
      {
         throw DocumentError("\"build\" must be an object")
      }

      var values: [String: Int] = [:]

      for (key, raw) in build.entries
      {
         if key == BUDGETS
         {
            try check_budgets(raw)
            continue
         }

         guard let setting = setting(key) else
         {
            throw DocumentError("unknown build setting \(JsonText.repr(key)) (known: \(known))")
         }

         values[key] = try setting.parse(raw)
      }

      return values
   }

   private static func check_budgets(_ raw: Json) throws
   {
      if raw.is_null
      {
         return
      }

      guard let budgets = raw.object else
      {
         throw DocumentError("\(BUDGETS) must be an object")
      }

      guard let owners = budgets.get(OWNERS, missing: [:]).object else
      {
         throw DocumentError("\(BUDGETS).\(OWNERS) must be an object of owner -> region budgets")
      }

      for (owner, regions) in owners.entries
      {
         guard owner == GLOBAL_OWNER || OWNER.start(of: owner) != nil else
         {
            throw DocumentError("\(BUDGETS): owner \(JsonText.repr(owner)) is not a namespace (such as " +
                                "capsule::audio) or \(GLOBAL_OWNER)")
         }

         try check_regions(regions, "\(BUDGETS).\(OWNERS).\(owner)")
      }

      let regions = budgets.shallow_copy()
      regions.remove(OWNERS)
      try check_regions(.object(regions), BUDGETS)
   }

   private static func check_regions(_ raw: Json, _ place: String) throws
   {
      let names = REGIONS.map(\.0).joined(separator: ", ")

      guard let regions = raw.object else
      {
         throw DocumentError("\(place) must be an object of region budgets (\(names))")
      }

      for (region, value) in regions.entries
      {
         guard let most = REGIONS.first(where: { $0.0 == region })?.1 else
         {
            throw DocumentError("\(place): unknown region \(JsonText.repr(region)) (regions: \(names))")
         }

         _ = try BuildSetting("\(place).\(region)", default: 0, 0...most, place).parse(value)
      }
   }
}

/// One setting of the engine's build.
struct BuildSetting
{
   private static let HEX = 16
   private static let HEX_DIGITS = 4
   private static let HEX_START = "0x"

   let key: String
   let default_value: Int
   let range: ClosedRange<Int>

   /// What it does, in a line.
   let text: String
   let is_power_of_two: Bool

   /// Whether it is shown and stored as a hexadecimal number.
   let is_hex: Bool

   /// The value must be a multiple of this.
   let step: Int

   /// Bits that must be 0.
   let reserved_bits: Int

   init(_ key: String, default default_value: Int, _ range: ClosedRange<Int>, _ text: String,
        is_power_of_two: Bool = false, is_hex: Bool = false, step: Int = 1, reserved_bits: Int = 0)
   {
      self.key = key
      self.default_value = default_value
      self.range = range
      self.text = text
      self.is_power_of_two = is_power_of_two
      self.is_hex = is_hex
      self.step = step
      self.reserved_bits = reserved_bits
   }

   /// The value a manifest or a user gives, checked.
   func parse(_ raw: Json) throws -> Int
   {
      let value: Int

      switch raw
      {
         case .int(let number):
            value = number

         case .string(let text):
            guard let number = BuildSetting.number(text.trimmed) else
            {
               throw DocumentError("\(key): \(JsonText.repr(text)) is not a number")
            }

            value = number

         case .big(let digits):
            throw DocumentError("\(key): \(digits) is outside \(show(range.lowerBound))..\(show(range.upperBound))")

         default:
            throw DocumentError("\(key): expected a number, got \(JsonText.repr(raw))")
      }

      guard range.contains(value) else
      {
         throw DocumentError("\(key): \(show(value)) is outside \(show(range.lowerBound))..\(show(range.upperBound))")
      }

      // Without its lowest set bit, a power of two is 0.
      guard !is_power_of_two || value & (value - 1) == 0 else
      {
         throw DocumentError("\(key): \(value) is not a power of two")
      }

      guard value % step == 0 else
      {
         throw DocumentError("\(key): \(value) is not a multiple of \(step)")
      }

      guard value & reserved_bits == 0 else
      {
         throw DocumentError("\(key): bits 13 and 15 of WAITCNT must be 0 (\(show(value)))")
      }

      return value
   }

   /// A decimal number, which may start with zeros, or a hexadecimal one after "0x".
   private static func number(_ text: String) -> Int?
   {
      if text.lowercased().hasPrefix(HEX_START)
      {
         return PythonNumber.parse(text)
      }

      let sign = text.hasPrefix("-") || text.hasPrefix("+") ? String(text.prefix(1)) : ""
      let digits = text.dropFirst(sign.count)
      let significant = digits.drop { $0 == "0" }

      // Zeros in front, which other numbers may not have; without them it reads the same.
      return PythonNumber.parse(digits.hasPrefix("0") && significant.first?.isNumber == true ? sign + significant
                                : text)
   }

   /// A value as it is written in a manifest; Python puts a minus sign after the "0x".
   func show(_ value: Int) -> String
   {
      guard is_hex else
      {
         return String(value)
      }

      let digits = String(value.magnitude, radix: BuildSetting.HEX, uppercase: true)
      let sign = value < 0 ? "-" : ""
      return BuildSetting.HEX_START + sign +
             String(repeating: "0", count: max(0, BuildSetting.HEX_DIGITS - digits.count - sign.count)) + digits
   }

   /// A value as it is stored in a manifest.
   func stored(_ value: Int) -> Json { is_hex ? .string(show(value)) : .int(value) }
}
