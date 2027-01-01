/// The names effect code may use, with their numbers: the lists of a structure.
public struct EffectCatalog
{
   /// Every list, in a fixed order.
   public static let LISTS = ["types", "categories", "statuses", "volatiles", "weathers", "side_conditions",
                              "field_conditions", "moves", "items", "passives", "species", "stats", "stages",
                              "move_flags", "tags", "texts", "messages", "cues", "roles", "species_fields",
                              "move_fields", "points", "resources", "delayed_hits", "forms", "field_effects",
                              "step_effects", "combine_methods", "combine_slots", "combine_items",
                              "encounter_methods", "map_kinds", "battle_kinds", "times_of_day"]

   /// A name and what goes with it.
   public struct Entry
   {
      public let name: String

      /// Whether a volatile condition keeps a counter, and a word.
      var has_counter = false
      var has_word = false

      /// A condition's own texts by name.
      var texts: OrderedMap<String, Int> = OrderedMap()

      /// How long a condition lasts unless its statement says so.
      var turns: Int?

      /// The number of a record role, and whether the record keeps it.
      var id: Int?
      var is_stored = true

      /// The slot of a combination a role stands for; nil when two methods disagree.
      var input: Int?

      init(_ name: String) { self.name = name }
   }

   /// The entries of each list.
   public let lists: [String: [Entry]]

   private let numbers: [String: [String: Int]]

   /// The place of each volatile condition's counter and word.
   let counters: [String: Int]
   let words: [String: Int]

   /// The range of each point's value, in the order of their numbers.
   let points: OrderedMap<String, ValueRange>

   private let roles: [String: Int]
   private let unstored_roles: Set<String>

   /// Makes a catalog of a structure's lists.
   init(_ lists: [String: [Entry]], points: OrderedMap<String, ValueRange>? = nil) throws
   {
      self.lists = lists
      self.points = points ?? EffectCatalog.POINTS
      numbers = lists.mapValues { entries in
         Dictionary(entries.enumerated().map { ($1.name, $0) }) { $1 }
      }

      let volatiles = lists["volatiles"] ?? []
      let slots = { (has: KeyPath<Entry, Bool>) in
         Dictionary(volatiles.filter { $0[keyPath: has] }.map(\.name).enumerated().map { ($1, $0) }) { $1 }
      }

      counters = slots(\.has_counter)
      words = slots(\.has_word)
      roles = Dictionary((lists["roles"] ?? []).enumerated().map { ($1.name, $1.id ?? $0) }) { $1 }
      unstored_roles = Set((lists["roles"] ?? []).filter { !$0.is_stored }.map(\.name))

      guard counters.count <= EffectLanguage.MAX_COUNTERS, words.count <= EffectLanguage.MAX_WORDS else
      {
         throw ScriptError("structure: at most \(EffectLanguage.MAX_COUNTERS) volatile counters and " +
                           "\(EffectLanguage.MAX_WORDS) words")
      }
   }

   /// The points of a structure that declares none.
   private static let POINTS: OrderedMap<String, ValueRange> = OrderedMap([
      ("power", EffectLanguage.WORD_RANGE), ("move_type", EffectLanguage.BYTE_RANGE),
      ("accuracy", EffectLanguage.WORD_RANGE), ("evasion", EffectLanguage.WORD_RANGE),
      ("crit", EffectLanguage.BYTE_RANGE), ("damage", EffectLanguage.WORD_RANGE),
      ("speed", EffectLanguage.WORD_RANGE), ("offense", EffectLanguage.WORD_RANGE),
      ("defense", EffectLanguage.WORD_RANGE), ("priority", EffectLanguage.INT8),
   ])

   /// The names of a list; none when there is no such list.
   public func names(_ list: String) -> [String] { (lists[list] ?? []).map(\.name) }

   /// Whether the structure has a list.
   func has(_ list: String) -> Bool { lists[list] != nil }

   /// A name's number in a list.
   public func number(_ list: String, _ name: String) -> Int? { numbers[list]?[name] }

   /// A condition's own text of a name.
   func own_text(_ kind: String, _ owner: String, _ name: String) -> Int?
   {
      guard let list = EffectLanguage.OWNER_KINDS[kind] ?? nil, let number = number(list, owner) else
      {
         return nil
      }

      return lists[list]![number].texts[name]
   }

   /// How long a condition of a list lasts by itself; 0 when that is not said.
   func turns(_ list: String, _ name: String) -> Int
   {
      return number(list, name).flatMap { lists[list]![$0].turns } ?? 0
   }

   /// A record role's number.
   func role(_ name: String) -> Int? { roles[name] }

   func is_unstored(role name: String) -> Bool { unstored_roles.contains(name) }

   /// The slots the roles of a combination stand for.
   func slots(_ list: String) -> [String: Int?]
   {
      return Dictionary((lists[list] ?? []).map { ($0.name, $0.input) }) { $1 }
   }

   /// The names of the slots' roles that stand for one place, for a message.
   func known_slots(_ list: String) -> String
   {
      let names = slots(list).filter { $0.value != nil }.keys.sorted()
      return names.isEmpty ? "none" : BattleChecks.listed(names)
   }
}
