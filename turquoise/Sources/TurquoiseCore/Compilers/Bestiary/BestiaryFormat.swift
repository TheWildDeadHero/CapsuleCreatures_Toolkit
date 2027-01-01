/// What a bestiary manifest may hold (the engine's tools/bestiary_compiler.py).
public enum BestiaryFormat
{
   /// The manifest's schema.
   public static let SCHEMA = "capsule.bestiary/1"

   // -- words --------------------------------------------------------------------------------------------------------

   /// The dex word for every entry in order.
   static let ALL_ENTRIES = "all"

   /// A scoped dex's word for every entry whose habitat lists an area under its level.
   static let HABITAT_ENTRIES = "habitat"

   /// The dex of a manifest without any.
   static let DEFAULT_DEX = "all"

   /// What raises a research task's counter, in the engine's order.
   static let TASK_EVENTS = ["recruited", "defeated", "transformed", "form_changed", "move_used", "seen"]

   /// The task event a move filters.
   static let MOVE_EVENT = "move_used"

   static let SEEN = "seen"
   static let CAUGHT = "caught"

   /// The reveal condition asking a research level.
   static let RESEARCH_LEVEL = "research_level"

   static let SAVE = "save"
   static let ROM = "rom"

   /// Where a parameter's values are kept.
   static let STORAGES = [ROM, SAVE]

   // -- limits -------------------------------------------------------------------------------------------------------

   static let MAX_ENTRIES = 0xFFFF
   static let MAX_PARAMETERS = 64
   static let MAX_DEXES = 32
   static let MAX_AREAS = 0xFFFE
   static let MAX_CHOICES = 0xFFFE
   static let MAX_FLAGS = 32

   /// A save parameter's value stays within a signed 32-bit number.
   static let MAX_SAVE_FLAGS = 31
   static let MAX_NUMBER_BITS = 32
   static let DEFAULT_NUMBER_BITS = 16
   static let MAX_TEXT = 255
   static let MAX_LIST = 255
   static let MAX_TIERS = 32

   /// Most habitat records, tier values, rules, conditions, steps or task entries in all: their offsets have 16 bits.
   static let MAX_RECORDS = 0xFFFF
   static let MAX_CONDITIONS = 255
   static let MAX_TASKS = 254
   static let MAX_STEPS = 255
   static let MAX_STEP_POINTS = 0xFFFF
   static let MAX_LEVELS = 255
   static let MAX_LEVEL_POINTS = 0xFFFF_FFFF
   static let LOWEST_NUMBER = Int(Int32.min)
   static let HIGHEST_NUMBER = Int(Int32.max)

   // -- numbers ------------------------------------------------------------------------------------------------------

   /// A species or area value naming none.
   static let NO_VALUE = 0xFFFF

   /// A function's id among what the reveal rules show: this plus its index, above every parameter's.
   static let FUNCTION_SUBJECT = 0x80

   // -- keys ---------------------------------------------------------------------------------------------------------

   static let FILE_KEYS: Set = ["schema", "id", "entries", "dexes", "parameters", "areas", "functions", "values"]
   static let ENTRY_KEYS: Set = ["key", "species"]
   static let DEX_KEYS: Set = ["name", "entries", "scope"]
   static let AREA_KEYS: Set = ["name", "maps"]
   static let TIER_KEYS: Set = ["name", "min"]
   static let RULE_KEYS: Set = ["params", "when"]
   static let AT_LEAST_KEYS: Set = ["param", "at_least"]
   static let RESEARCH_LEVEL_KEYS: Set = ["research_level", "research"]
   static let TASK_KEYS: Set = ["name", "event", "move", "counter", "steps", "points", "entries"]
   static let OVERRIDE_KEYS: Set = ["add", "remove", "hidden"]

   /// The results the engine computes for every entry.
   enum FunctionKind: String, CaseIterable
   {
      /// The areas an entry's species appears in.
      case habitat

      /// Which parameters and functions an entry shows.
      case reveal

      /// The unowned held items of an entry's species.
      case held_items

      /// Tasks whose counters events raise, with points and levels.
      case research

      static let WORDS = allCases.map(\.rawValue).joined(separator: ", ")

      var keys: Set<String>
      {
         switch self
         {
            case .habitat: return ["name", "kind", "tiers"]
            case .reveal: return ["name", "kind", "rules"]
            case .held_items: return ["name", "kind"]
            case .research: return ["name", "kind", "tasks", "levels"]
         }
      }
   }

   /// What a parameter's value is, in the engine's order.
   enum ValueKind: String, CaseIterable
   {
      case number, text, choice, flags, species, area

      /// The settings a parameter of it has besides its name, kind, storage and default.
      var settings: [String]
      {
         switch self
         {
            case .number: return ["bits", "min", "max"]
            case .text: return ["max"]
            case .choice: return ["choices"]
            case .flags: return ["flags"]
            case .species, .area: return []
         }
      }
   }

   /// The kind word of a list parameter; its items' kind is its "of".
   static let LIST = "list"
   static let LIST_SETTINGS = ["of", "length", "bits", "min", "max", "choices", "flags"]
   static let PARAMETER_KEYS = ["name", "kind", "storage", "default"]
   static let KINDS = ValueKind.allCases.map(\.rawValue) + [LIST]
   static let ITEM_KINDS = ValueKind.allCases.filter { $0 != .text }.map(\.rawValue)

   // -- checks -------------------------------------------------------------------------------------------------------

   /// Refuses anything but an object with known keys, and names the known ones.
   @discardableResult
   static func check_keys(_ value: Json, _ allowed: Set<String>, _ where_: String) throws -> JsonObject
   {
      guard let found = value.object else
      {
         throw ManifestError("\(where_): expected an object")
      }

      let unknown = found.keys.filter { !allowed.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): unknown key(s) \(unknown.joined(separator: ", ")) (allowed: " +
                             "\(allowed.sorted().joined(separator: ", ")))")
      }

      return found
   }

   /// A whole number inside a range.
   static func integer(_ value: Json, _ lowest: Int, _ highest: Int, _ where_: String) throws -> Int
   {
      guard let number = value.integer, number >= lowest, number <= highest else
      {
         throw ManifestError("\(where_): expected an integer \(lowest) to \(highest), got \(JsonText.repr(value))")
      }

      return number
   }

   /// A name that is not empty and not among those before it.
   static func name(_ object: JsonObject, _ key: String, _ where_: String, _ seen: inout Set<String>) throws -> String
   {
      guard let name = object.text(key), !name.is_blank else
      {
         throw ManifestError("\(where_): needs a \(key)")
      }

      guard seen.insert(name).inserted else
      {
         throw ManifestError("\(where_): \(key) \(JsonText.repr(name)) given twice")
      }

      return name
   }

   /// The place of a name; a list or an object is none at all and stops the compile with the engine's own words.
   static func look_up(_ value: Json, _ places: [String: Int], _ file: String) throws -> Int?
   {
      switch value
      {
         case .array:
            throw ManifestError("\(file): unhashable type: 'list'")

         case .object:
            throw ManifestError("\(file): unhashable type: 'dict'")

         default:
            return value.text.flatMap { places[$0] }
      }
   }

   /// Whether numbers rise, each above the one before.
   static func rises(_ numbers: [Int]) -> Bool { zip(numbers, numbers.dropFirst()).allSatisfy { $0 < $1 } }
}
