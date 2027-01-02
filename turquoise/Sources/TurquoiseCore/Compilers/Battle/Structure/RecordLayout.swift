/// How a creature's record is laid out: which roles it holds, and where (the engine's tools/battlec/layout.py).
public struct RecordLayout
{
   /// A role the layout declares itself.
   public struct CustomRole
   {
      public let name: String
      public internal(set) var id: Int

      /// Its first bit, or nil when it is computed on reading.
      public let offset: Int?

      /// Bits of an element, and elements.
      public let width: Int
      public let count: Int

      /// What a new record holds.
      public let `default`: Int

      public let name_hash: Int

      /// The number it is found by when a record moves to another game.
      public var transfer_key: Int { shared_name.map(RecordRoleTable.role_key) ?? RecordRoleTable.role_key(name) }

      /// The name every game knows the role by, when it is not the layout's own.
      var shared_name: String?
   }

   /// A role's number and shape.
   public struct Shape: Equatable
   {
      public let id: Int
      public let width: Int
      public let count: Int
   }

   /// What the platform and the battle allow.
   struct Limits
   {
      var record_bytes = BattlePlatform.GBA.max_record_bytes
      var party_size = BattlePlatform.GBA.max_party_size
      var stat_count = RecordRoleTable.DEFAULT_STAT_COUNT
      var status_count = 0

      /// Whether battles use the layout, which then needs their roles.
      var is_battle = true
   }

   private static let LAYOUT_KEYS: Set = ["party_size", "move_slots", "roles", "transfer_defaults", "status_bits"]
   private static let ROLE_KEYS: Set = ["role", "width", "count", "party"]
   private static let CUSTOM_KEYS: Set = ["custom", "width", "count", "default", "stored", "party"]

   /// Keys a battle's layout must have.
   private static let REQUIRED_KEYS = ["party_size", "move_slots"]

   private static let AUTO = "auto"
   private static let DEFAULT_STATUS_BITS = 4
   static let MAX_STATUS_BITS = 6

   /// Automatic status bits take this share of the role: a half.
   private static let AUTO_STATUS_SHARE = 2

   private static let BITS_PER_BYTE = 8
   private static let BITS_PER_WORD = 32
   private static let BYTES_PER_WORD = 4

   // Marks in the fingerprint before what differs from the engine's shapes.
   private static let STAT_COUNT_TAG = 0x100
   private static let WIDTH_TAG = 0x200
   private static let COUNT_TAG = 0x300
   private static let CUSTOM_TAG = 0x400
   private static let PARTY_SIZE_TAG = 0x500
   private static let STATUS_BITS_TAG = 0x600
   private static let PARTY_ROLE_TAG = 0x700

   /// The first bit of every engine role (`RecordRoleTable.ROLE_ABSENT` when it is left out), its width and count.
   public private(set) var offsets = RecordRoleTable.ROLES.map { _ in RecordRoleTable.ROLE_ABSENT }
   public private(set) var widths = RecordRoleTable.ROLES.map(\.width)
   public private(set) var counts: [Int] = []

   /// The layout's own roles, and those computed on reading.
   public internal(set) var custom: [CustomRole] = []
   public internal(set) var unstored: [CustomRole] = []

   /// The stored roles, in record order.
   public private(set) var roles: [String] = []

   /// The roles only party members hold.
   public private(set) var party_roles: [String] = []

   /// The record's size, and the size of the part kept in the boxes.
   public private(set) var bytes = 0
   public private(set) var box_bytes = 0
   public private(set) var bits = 0

   /// The layout's fingerprint, and the record's alone.
   public private(set) var hash = 0
   public private(set) var record_hash = 0

   public let stat_count: Int
   public private(set) var move_slots = RecordRoleTable.DEFAULT_MOVE_SLOTS
   public private(set) var party_size = RecordRoleTable.DEFAULT_PARTY_SIZE

   /// Bits of the primary_status role that hold the status.
   public private(set) var status_bits = DEFAULT_STATUS_BITS

   /// What a stat's roles get when a record without the stat arrives.
   public private(set) var transfer_defaults: OrderedMap<String, OrderedMap<String, Int>> = OrderedMap()

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Checks that a battle's layout states its party size and move slots.
   static func require_counts(_ value: Json, _ where_: String) throws
   {
      guard let layout = value.object else
      {
         throw ManifestError("\(where_): an object {\"party_size\": n, \"move_slots\": n, \"roles\": [...]} (a " +
                             "battle states its party size and move slots)")
      }

      let missing = REQUIRED_KEYS.filter { !layout.has($0) }

      guard missing.isEmpty else
      {
         throw ManifestError("\(where_): needs \(BattleChecks.listed(missing)) (no default)")
      }
   }

   /// Packs a layout: a list of roles, or an object with the list and the counts.
   init(_ value: Json, _ given_where: String, _ limits: Limits = Limits()) throws
   {
      var (listed, where_) = (value, given_where)
      var defaults: Json = .object(JsonObject())
      var status_choice: Json = .string(RecordLayout.AUTO)
      stat_count = limits.stat_count

      if value.object != nil
      {
         let layout = try BattleChecks.keys(value, RecordLayout.LAYOUT_KEYS, where_)
         move_slots = try BattleChecks.integer(layout.get("move_slots", missing: .int(move_slots)), 1,
                                               RecordRoleTable.MAX_MOVE_SLOTS, "\(where_).move_slots")
         party_size = try BattleChecks.integer(layout.get("party_size", missing: .int(party_size)), 1,
                                               limits.party_size, "\(where_).party_size")
         defaults = layout.get("transfer_defaults", missing: defaults)
         status_choice = layout.get("status_bits", missing: status_choice)
         listed = layout["roles"]
         where_ += ".roles"
      }

      status_bits = try RecordLayout.status_id_bits(status_choice, limits.status_count, "\(where_): status_bits")

      guard party_size <= limits.party_size else
      {
         throw ManifestError("\(where_): a party of \(party_size), the engine holds at most \(limits.party_size)")
      }

      guard let entries = listed.array, entries.count > 0 else
      {
         throw ManifestError("\(where_): a list of role entries")
      }

      counts = RecordRoleTable.ROLES.map { role in
         role.rule == .stat ? limits.stat_count : (role.rule == .move ? move_slots : role.count)
      }

      try pack(entries, where_)
      try finish(where_, limits)
      transfer_defaults = try read_transfer_defaults(defaults, "\(given_where).transfer_defaults")
   }

   /// The bits of the primary_status role that hold the status; the rest count its turns.
   static func status_id_bits(_ choice: Json, _ status_count: Int, _ where_: String) throws -> Int
   {
      let width = RecordRoleTable.role("primary_status")!.width
      let need = max(1, Int.bitWidth - status_count.leadingZeroBitCount)

      guard need <= MAX_STATUS_BITS else
      {
         throw ManifestError("\(where_): \(status_count) statuses need \(need) status bits; at most " +
                             "\(MAX_STATUS_BITS)")
      }

      guard choice.text != AUTO else
      {
         return max(min(width / AUTO_STATUS_SHARE, MAX_STATUS_BITS), need)
      }

      let bits = try BattleChecks.integer(choice, 1, min(width, MAX_STATUS_BITS), where_)

      guard bits >= need else
      {
         throw ManifestError("\(where_): \(bits) bits hold ids up to \((1 << bits) - 1), the data has " +
                             "\(status_count) statuses")
      }

      return bits
   }

   // -- packing ------------------------------------------------------------------------------------------------------

   /// A role entry as it is read.
   private struct Entry
   {
      let value: Json
      let name: String

      /// The shape of a role of the layout's own.
      var own: (width: Int, count: Int, start: Int)?

      var is_stored = true
   }

   private static func is_party_entry(_ value: Json, _ where_: String) throws -> Bool
   {
      guard let entry = value.object, entry.has("party") else
      {
         return false
      }

      guard let party = entry["party"].flag else
      {
         throw ManifestError("\(where_).party: true (only party members hold it) or false")
      }

      guard !party || entry["stored"].flag != false else
      {
         throw ManifestError("\(where_): an unstored role takes no record bits, so it has no part")
      }

      return party
   }

   private static func read_entry(_ value: Json, _ where_: String) throws -> Entry
   {
      if value.object?.has("custom") == true
      {
         return try read_custom(value, where_)
      }

      let given = try value.object.map { _ in try BattleChecks.keys(value, ROLE_KEYS, where_)["role"] } ?? value
      let retired = RecordRoleTable.RETIRED_ROLES

      if value.object != nil, let name = given.text, retired.contains(name)
      {
         let shown = JsonText.repr(name)
         throw ManifestError("\(where_): \(shown) is a custom role now: {\"custom\": \(shown), \"width\": ...}")
      }

      guard let name = given.text, let role = RecordRoleTable.role(name) else
      {
         let known = RecordRoleTable.ROLE_NAMES.filter { !retired.contains($0) }
         throw ManifestError("\(where_): unknown role \(JsonText.repr(given)) (engine roles: " +
                             "\(BattleChecks.listed(known)); or {\"custom\": name, \"width\": bits})")
      }

      // The bare name of a role the engine gave up is a role of the layout's own with the shape it had.
      return Entry(value: value, name: name, own: role.rule == .retired ? (role.width, role.count, 0) : nil)
   }

   private static func read_custom(_ value: Json, _ where_: String) throws -> Entry
   {
      let entry = try BattleChecks.keys(value, CUSTOM_KEYS, where_)

      guard let name = entry.text("custom"), BattleChecks.is_lower_name(name) else
      {
         throw ManifestError("\(where_): custom must be a lower-case identifier, got \(JsonText.repr(entry["custom"]))")
      }

      guard RecordRoleTable.role(name).map({ $0.rule == .retired }) ?? true else
      {
         throw ManifestError("\(where_): \(JsonText.repr(name)) is an engine role (list it by name)")
      }

      guard entry.has("width") else
      {
         throw ManifestError("\(where_): a custom role needs a width (1-\(RecordRoleTable.MAX_ROLE_BITS) bits)")
      }

      let width = try BattleChecks.integer(entry["width"], 1, RecordRoleTable.MAX_ROLE_BITS, "\(where_).width")
      let count = try BattleChecks.integer(entry.get("count", missing: 1), 1, RecordRoleTable.MAX_CUSTOM_COUNT,
                                           "\(where_).count")
      let start = try BattleChecks.integer(entry.get("default", missing: 0), 0, (1 << width) - 1, "\(where_).default")

      guard let stored = entry.get("stored", missing: true).flag else
      {
         throw ManifestError("\(where_).stored: true (the record holds it) or false (computed on read)")
      }

      return Entry(value: value, name: name, own: (width, count, start), is_stored: stored)
   }

   /// Places the roles: the ones the boxes keep first, then the party's, each in the manifest's order.
   private mutating func pack(_ entries: JsonArray, _ where_: String) throws
   {
      let flagged = try entries.items.enumerated().map { index, value in
         (place: "\(where_)[\(index)]", value: value,
          is_party: try RecordLayout.is_party_entry(value, "\(where_)[\(index)]"))
      }

      var hash = RecordRoleTable.Hash()

      for (place, value, is_party) in flagged.filter({ !$0.is_party }) + flagged.filter(\.is_party)
      {
         if is_party && box_bytes == 0
         {
            // The party's part starts at a word: what the boxes keep is a whole record of its own.
            box_bytes = RecordLayout.whole_words(bits)
            bits = box_bytes * RecordLayout.BITS_PER_BYTE
         }

         let entry = try RecordLayout.read_entry(value, place)

         guard !roles.contains(entry.name), !unstored.contains(where: { $0.name == entry.name }) else
         {
            throw ManifestError("\(place): role \(JsonText.repr(entry.name)) listed twice")
         }

         guard entry.own == nil || custom.count + unstored.count < RecordRoleTable.MAX_CUSTOM_ROLES else
         {
            throw ManifestError("\(place): at most \(RecordRoleTable.MAX_CUSTOM_ROLES) custom roles (stored and " +
                                "unstored)")
         }

         if let own = entry.own, !entry.is_stored
         {
            unstored.append(CustomRole(name: entry.name, id: 0, offset: nil, width: own.width, count: own.count,
                                       default: own.start, name_hash: RecordRoleTable.name_hash(entry.name)))
            continue
         }

         roles.append(entry.name)

         if is_party
         {
            party_roles.append(entry.name)
            hash.fold(RecordLayout.PARTY_ROLE_TAG)
         }

         if let own = entry.own
         {
            place_custom(entry.name, own, &hash)
         }
         else
         {
            try place_engine_role(entry, place, &hash)
         }
      }

      record_hash = hash.value
      finish_hash(hash)
   }

   private static func whole_words(_ bits: Int) -> Int { (bits + BITS_PER_WORD - 1) / BITS_PER_WORD * BYTES_PER_WORD }

   /// Moves on to the next byte before a role of a byte or more, which is then read faster.
   private mutating func align(for size: Int)
   {
      let rest = bits % RecordLayout.BITS_PER_BYTE
      bits += size >= RecordLayout.BITS_PER_BYTE && rest != 0 ? RecordLayout.BITS_PER_BYTE - rest : 0
   }

   private mutating func place_custom(_ name: String, _ own: (width: Int, count: Int, start: Int),
                                      _ hash: inout RecordRoleTable.Hash)
   {
      align(for: own.width * own.count)
      let name_hash = RecordRoleTable.name_hash(name)

      if let old = RecordRoleTable.number(name), RecordRoleTable.ROLES[old].width == own.width,
         RecordRoleTable.ROLES[old].count == own.count
      {
         // As the engine's role it was, so its records stay what they were.
         hash.fold(old)
      }
      else
      {
         [RecordLayout.CUSTOM_TAG, name_hash, own.width, own.count].forEach { hash.fold($0) }
      }

      custom.append(CustomRole(name: name, id: RecordRoleTable.CUSTOM_ROLE_BASE + custom.count, offset: bits,
                               width: own.width, count: own.count, default: own.start, name_hash: name_hash))
      bits += own.width * own.count
   }

   private mutating func place_engine_role(_ entry: Entry, _ where_: String, _ hash: inout RecordRoleTable.Hash) throws
   {
      let id = RecordRoleTable.number(entry.name)!
      let role = RecordRoleTable.ROLES[id]

      if let given = entry.value.object, given.has("width")
      {
         guard let most = RecordRoleTable.ROLE_MAX_WIDTHS[entry.name] else
         {
            throw ManifestError("\(where_): the width of role \(JsonText.repr(entry.name)) is fixed (\(role.width) " +
                                "bits)")
         }

         widths[id] = try BattleChecks.integer(given["width"], 1, most, "\(where_).width")
      }

      if let given = entry.value.object, given.has("count")
      {
         guard let most = RecordRoleTable.ROLE_MAX_COUNTS[entry.name] else
         {
            let by = role.rule == .move ? "move_slots" : (role.rule == .stat ? "stats" : "1")
            throw ManifestError("\(where_): the count of role \(JsonText.repr(entry.name)) is fixed by the layout " +
                                "(\(by))")
         }

         counts[id] = try BattleChecks.integer(given["count"], 1, most, "\(where_).count")
      }

      align(for: widths[id] * counts[id])
      offsets[id] = bits
      hash.fold(id)

      // Shapes count only where they differ from the engine's.
      if role.rule == .stat && stat_count != RecordRoleTable.DEFAULT_STAT_COUNT
      {
         hash.fold(RecordLayout.STAT_COUNT_TAG | stat_count)
      }

      if widths[id] != role.width
      {
         hash.fold(RecordLayout.WIDTH_TAG | widths[id])
      }

      if (role.rule == .move || role.rule == .chosen) && counts[id] != role.count
      {
         hash.fold(RecordLayout.COUNT_TAG | counts[id])
      }

      bits += widths[id] * counts[id]
   }

   /// The fingerprints: the record's leaves out the party's size, so a party that grows keeps its saves.
   private mutating func finish_hash(_ packed: RecordRoleTable.Hash)
   {
      var (whole, record) = (packed, packed)

      if party_size != RecordRoleTable.DEFAULT_PARTY_SIZE
      {
         whole.fold(RecordLayout.PARTY_SIZE_TAG | party_size)
      }

      if status_bits != RecordLayout.DEFAULT_STATUS_BITS
      {
         whole.fold(RecordLayout.STATUS_BITS_TAG | status_bits)
         record.fold(RecordLayout.STATUS_BITS_TAG | status_bits)
      }

      hash = whole.value
      record_hash = record.value
   }

   private mutating func finish(_ where_: String, _ limits: Limits) throws
   {
      let missing = limits.is_battle ? RecordRoleTable.REQUIRED_ROLES.filter { !roles.contains($0) } : []

      guard missing.isEmpty else
      {
         throw ManifestError("\(where_): battles need the role(s) \(BattleChecks.listed(missing))")
      }

      bytes = RecordLayout.whole_words(bits)

      guard bytes <= limits.record_bytes else
      {
         throw ManifestError("\(where_): the record needs \(bytes) bytes, the engine stores at most " +
                             "\(limits.record_bytes)")
      }

      box_bytes = party_roles.isEmpty ? bytes : box_bytes
      try RecordRoleTable.check_key_collisions(custom.map(\.name), RecordRoleTable.role_key, "custom roles", where_)

      // The roles computed on reading follow the stored ones.
      for index in unstored.indices
      {
         unstored[index].id = RecordRoleTable.CUSTOM_ROLE_BASE + custom.count + index
      }
   }

   private func read_transfer_defaults(_ value: Json,
                                       _ where_: String) throws -> OrderedMap<String, OrderedMap<String, Int>>
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_): an object {stat name: value or {per-stat role: value}}")
      }

      let held = RecordRoleTable.PER_STAT_ROLES.filter {
         offsets[RecordRoleTable.number($0)!] != RecordRoleTable.ROLE_ABSENT
      }

      return OrderedMap(try given.entries.map { stat, value in
         let place = "\(where_).\(stat)"
         let by_role = value.object ?? JsonObject(held.map { ($0, value) })

         if let unknown = by_role.keys.first(where: { !held.contains($0) })
         {
            throw ManifestError("\(place): \(JsonText.repr(unknown)) is no per-stat role of the layout (" +
                                "\(held.isEmpty ? "none" : BattleChecks.listed(held)))")
         }

         return (stat, OrderedMap(try by_role.entries.map { role, value in
            (role, try BattleChecks.integer(value, 0, (1 << widths[RecordRoleTable.number(role)!]) - 1,
                                            "\(place).\(role)"))
         }))
      })
   }

   // -- asking -------------------------------------------------------------------------------------------------------

   /// A role the record holds, or nil.
   public func role_info(_ name: String) -> Shape?
   {
      if let own = custom.first(where: { $0.name == name })
      {
         return Shape(id: own.id, width: own.width, count: own.count)
      }

      guard let id = RecordRoleTable.number(name), offsets[id] != RecordRoleTable.ROLE_ABSENT else
      {
         return nil
      }

      return Shape(id: id, width: widths[id], count: counts[id])
   }

   /// A role computed on reading, or nil.
   public func unstored_info(_ name: String) -> Shape?
   {
      return unstored.first { $0.name == name }.map { Shape(id: $0.id, width: $0.width, count: $0.count) }
   }

   /// The number of a role the layout has, stored or not.
   public func id(_ name: String) -> Int? { (role_info(name) ?? unstored_info(name))?.id }

   /// Whether the layout has a role, stored or not.
   public func has(_ name: String) -> Bool { id(name) != nil }

   /// The stored roles and the ones computed on reading.
   public var all_roles: [String] { roles + unstored.map(\.name) }

   /// The highest value an element of a role holds.
   public func role_max_value(_ name: String) -> Int
   {
      let own = custom.first { $0.name == name } ?? unstored.first { $0.name == name }
      return (1 << (own?.width ?? RecordRoleTable.number(name).map { widths[$0] } ?? 0)) - 1
   }

   /// Checks that the engine roles are wide enough for the data's values.
   func check_fits(_ needs: [(String, Int)], _ where_: String) throws
   {
      for (name, need) in needs
      {
         let id = RecordRoleTable.number(name)!

         if offsets[id] != RecordRoleTable.ROLE_ABSENT && need > role_max_value(name)
         {
            throw ManifestError("\(where_): role \(JsonText.repr(name)) is \(widths[id]) bits wide, the data needs " +
                                "values up to \(need)")
         }
      }
   }
}
