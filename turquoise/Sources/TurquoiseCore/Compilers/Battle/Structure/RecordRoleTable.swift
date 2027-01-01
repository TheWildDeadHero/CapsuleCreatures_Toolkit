/// The roles a creature's record may hold (the engine's tools/battlec/layout.py).
public enum RecordRoleTable
{
   /// What decides how many elements a role has.
   public enum CountRule
   {
      /// Always one.
      case one

      /// One per stat.
      case stat

      /// One per move slot.
      case move

      /// The layout chooses.
      case chosen

      /// The engine gave the role up; a layout names it as a role of its own.
      case retired
   }

   /// An engine role with the shape it has when a layout does not choose one.
   public struct Role
   {
      public let name: String

      /// Bits of an element.
      public let width: Int

      /// Elements.
      public let count: Int

      public let rule: CountRule

      init(_ name: String, _ width: Int, _ count: Int = 1, _ rule: CountRule = .one)
      {
         self.name = name
         self.width = width
         self.count = count
         self.rule = rule
      }
   }

   static let DEFAULT_STAT_COUNT = 6
   public static let DEFAULT_MOVE_SLOTS = 4
   public static let MAX_MOVE_SLOTS = 8
   public static let DEFAULT_PARTY_SIZE = 6

   private static let NAME_CODES = 12

   /// Hexadecimal digits of a transfer number.
   private static let KEY_DIGITS = 8

   /// Every engine role, in the order of their numbers.
   public static let ROLES = [
      Role("species_key", 32), Role("seed", 32), Role("owner_id", 16), Role("owner_secret", 16, 1, .retired),
      Role("experience", 24), Role("level", 8), Role("moves", 16, DEFAULT_MOVE_SLOTS, .move),
      Role("pp", 7, DEFAULT_MOVE_SLOTS, .move), Role("pp_ups", 2, DEFAULT_MOVE_SLOTS, .move),
      Role("stat_genes", 5, DEFAULT_STAT_COUNT, .stat), Role("stat_training", 8, DEFAULT_STAT_COUNT, .stat),
      Role("stat_awaken", 8, DEFAULT_STAT_COUNT, .stat), Role("trait", 5), Role("passive_selector", 4),
      Role("held_item", 16), Role("current_hp", 16), Role("primary_status", 8), Role("friendship", 8, 1, .retired),
      Role("form", 8, 1, .retired), Role("nicknamed", 1, 1, .retired), Role("nickname", 8, NAME_CODES, .chosen),
      Role("owner_name", 8, NAME_CODES, .retired), Role("capture_device", 32, 1, .retired), Role("text_language", 8),
   ]

   /// Their names, in the order of their numbers.
   public static let ROLE_NAMES = ROLES.map(\.name)

   private static let NUMBERS = Dictionary(uniqueKeysWithValues: ROLE_NAMES.enumerated().map { ($1, $0) })

   /// The roles with an element per stat.
   public static let PER_STAT_ROLES = ROLES.filter { $0.rule == .stat }.map(\.name)

   /// The roles the engine gave up.
   public static let RETIRED_ROLES = ROLES.filter { $0.rule == .retired }.map(\.name)

   /// The widest element a layout may choose; the width of other roles is fixed.
   public static let ROLE_MAX_WIDTHS = ["seed": 32, "owner_id": 32, "experience": 32, "level": 8, "moves": 16, "pp": 8,
                                        "pp_ups": 8, "stat_genes": 8, "stat_training": 8, "stat_awaken": 8,
                                        "trait": 8, "passive_selector": 8, "held_item": 16, "current_hp": 16,
                                        "text_language": 8]

   /// The most elements a layout may choose.
   public static let ROLE_MAX_COUNTS = ["nickname": NAME_CODES]

   /// Roles every battle needs.
   public static let REQUIRED_ROLES = ["species_key", "level", "experience", "moves", "primary_status"]

   public static let MAX_CUSTOM_ROLES = 32

   /// The number of a layout's first own role.
   public static let CUSTOM_ROLE_BASE = 0x80

   public static let MAX_CUSTOM_COUNT = 255
   public static let MAX_ROLE_BITS = 32

   /// The offset of a role the layout leaves out.
   public static let ROLE_ABSENT = 0xFFFF

   static let ROLE_KEY_PREFIX = "role:"
   private static let STAT_KEY_PREFIX = "stat:"

   private static let FNV_OFFSET_BASIS: UInt32 = 0x811C9DC5
   private static let FNV_PRIME: UInt32 = 0x01000193

   /// An engine role's number, or nil for another name.
   public static func number(_ name: String) -> Int? { NUMBERS[name] }

   /// An engine role by name.
   public static func role(_ name: String) -> Role? { NUMBERS[name].map { ROLES[$0] } }

   /// The widest element a layout may give an engine role.
   public static func role_width_max(_ name: String) -> Int { ROLE_MAX_WIDTHS[name] ?? role(name)?.width ?? 0 }

   /// The most elements a layout may give an engine role.
   public static func role_count_max(_ name: String) -> Int { ROLE_MAX_COUNTS[name] ?? role(name)?.count ?? 0 }

   /// The number a layout's own role is found by.
   static func name_hash(_ name: String) -> Int
   {
      return Int(name.utf8.reduce(FNV_OFFSET_BASIS) { ($0 ^ UInt32($1)) &* FNV_PRIME })
   }

   /// The number a layout's own role is found by when a record moves to another game.
   static func role_key(_ name: String) -> Int { name_hash(ROLE_KEY_PREFIX + name) }

   /// The number a stat is found by when a record moves to another game.
   static func stat_key(_ name: String) -> Int { name_hash(STAT_KEY_PREFIX + name) }

   /// Refuses names whose numbers for record transfers are the same.
   static func check_key_collisions(_ names: [String], _ key: (String) -> Int, _ what: String,
                                    _ where_: String) throws
   {
      var seen: [Int: String] = [:]

      for name in names
      {
         let number = key(name)

         if let other = seen[number]
         {
            throw ManifestError("\(where_): the \(what) \(JsonText.repr(other)) and \(JsonText.repr(name)) have the " +
                                "same transfer key 0x\(number.hexadecimal(digits: KEY_DIGITS)); rename one")
         }

         seen[number] = name
      }
   }

   /// The layout's fingerprint while it is worked out.
   struct Hash
   {
      private var state = FNV_OFFSET_BASIS

      /// The fingerprint so far.
      var value: Int { Int(state) }

      /// Takes in a whole number.
      mutating func fold(_ value: Int) { state = (state ^ UInt32(truncatingIfNeeded: value)) &* FNV_PRIME }
   }
}

extension Int
{
   private static let HEXADECIMAL = 16

   /// The number in capital hexadecimal digits, with zeros in front up to a length.
   func hexadecimal(digits: Int) -> String
   {
      let shown = String(self, radix: Int.HEXADECIMAL, uppercase: true)
      return String(repeating: "0", count: Swift.max(0, digits - shown.count)) + shown
   }
}
