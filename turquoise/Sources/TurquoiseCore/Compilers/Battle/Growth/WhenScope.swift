/// What a condition ("when") over a creature reads: inputs with their ranges, and words that stand for numbers.
public struct WhenScope
{
   public static let TRIGGER_INPUT = "trigger"
   public static let ITEM_INPUT = "item"

   /// Before an item's name in a condition.
   public static let ITEM_PREFIX = "item."

   /// Before a finished stat's name in a condition.
   public static let STAT_PREFIX = "stat."

   private static let UNREAD_ROLES: Set = ["species_key"]
   private static let MAX_WHOLE_BITS = 31
   private static let HALF_BITS = 16
   private static let HALF_MASK = (1 << HALF_BITS) - 1

   /// What an input is.
   enum Kind
   {
      /// Something one creature has: a role, a stat, a known move, its passive or a type.
      case creature

      /// A flag or variable of the game.
      case game

      case other
   }

   /// Which part of a role an input is.
   enum Part: Equatable
   {
      case whole
      case high
      case low
      case stat(String)
      case element(Int)

      /// The part of a record's value.
      func value(of value: Json) -> Int
      {
         switch self
         {
            case .whole:
               return value.whole ?? 0

            case .high:
               return (value.whole ?? 0) >> HALF_BITS & HALF_MASK

            case .low:
               return (value.whole ?? 0) & HALF_MASK

            case .stat(let name):
               return value.object?[name].whole ?? 0

            case .element(let index):
               return value.array?.items.dropFirst(index).first?.whole ?? 0
         }
      }
   }

   /// The inputs and their ranges, in the order they are offered.
   public private(set) var ranges: OrderedMap<String, ValueRange> = OrderedMap()

   /// The words and their numbers.
   public private(set) var constants: [String: Int]

   /// What each input is, for the scopes that read several creatures.
   private(set) var kinds: [String: Kind] = [:]

   /// The inputs of each role.
   private(set) var roles: OrderedMap<String, [(input: String, part: Part)]> = OrderedMap()

   /// What the scope is made from.
   struct Source
   {
      let layout: RecordLayout
      let stats: [BattleStats.Stat]
      let fields: [SpeciesFields.Field]
      let contexts: [GrowthContext]
      let items: [String]
      let constants: [String: Int]
   }

   init(_ source: Source, _ where_: String) throws
   {
      constants = source.constants
      add_roles(source)

      for stat in source.stats
      {
         add(WhenScope.STAT_PREFIX + stat.name, ValueRange(0, BattleChecks.U16_MAX), .creature)
      }

      for field in source.fields
      {
         ranges[BattleProgression.SPECIES_PREFIX + field.name] = ValueRange(0, field.max)
      }

      ranges[WhenScope.TRIGGER_INPUT] = ValueRange(0, GrowthRules.TRIGGERS.count - 1)
      ranges[WhenScope.ITEM_INPUT] = ValueRange(0, source.items.count)

      for context in source.contexts
      {
         ranges[context.name] = context.range
      }

      try add_words(source, where_)
   }

   /// Adds an input.
   mutating func add(_ name: String, _ range: ValueRange, _ kind: Kind = .other)
   {
      ranges[name] = range
      kinds[name] = kind
   }

   /// Adds an input unless something has the name.
   mutating func add_free(_ name: String, _ range: ValueRange, _ kind: Kind = .other)
   {
      if !ranges.contains(name) && constants[name] == nil
      {
         add(name, range, kind)
      }
   }

   /// Adds a word.
   mutating func add(word: String, _ value: Int) { constants[word] = value }

   /// Adds a word unless something has the name.
   mutating func add_free(word: String, _ value: Int)
   {
      if !ranges.contains(word) && constants[word] == nil
      {
         constants[word] = value
      }
   }

   private mutating func add_roles(_ source: Source)
   {
      let layout = source.layout
      let own = layout.custom.map(\.name)
      let names = RecordRoleTable.ROLE_NAMES.filter { !own.contains($0) } + own + layout.unstored.map(\.name)
      let stats = source.stats.map(\.name)

      for name in names where !WhenScope.UNREAD_ROLES.contains(name)
      {
         guard let shape = layout.role_info(name) ?? layout.unstored_info(name) else
         {
            continue
         }

         let whole = ValueRange(0, layout.role_max_value(name))
         let half = ValueRange(0, WhenScope.HALF_MASK)
         var parts: [(input: String, part: Part)]?
         var range = whole

         if shape.count == 1
         {
            let is_wide = shape.width > WhenScope.MAX_WHOLE_BITS
            parts = is_wide ? [("\(name)_hi", .high), ("\(name)_lo", .low)] : [(name, .whole)]
            range = is_wide ? half : whole
         }
         else if RecordRoleTable.PER_STAT_ROLES.contains(name) && shape.count == stats.count
         {
            parts = stats.map { ("\(name).\($0)", .stat($0)) }
         }
         else if own.contains(name) && shape.width <= WhenScope.MAX_WHOLE_BITS
         {
            parts = (0..<shape.count).map { ("\(name).\($0)", .element($0)) }
         }

         guard let parts else
         {
            continue
         }

         roles[name] = parts

         for part in parts
         {
            add(part.input, range, .creature)
         }
      }
   }

   private mutating func add_words(_ source: Source, _ where_: String) throws
   {
      var words = OrderedMap(GrowthRules.TRIGGERS.enumerated().map { ($1, $0) })

      for (index, item) in source.items.enumerated()
      {
         let word = BattleChecks.identifier(item).lowercased()
         words[WhenScope.ITEM_PREFIX + word] = index + 1
         words[word] = words[word] ?? index + 1
      }

      for context in source.contexts
      {
         for (index, value) in context.values.enumerated()
         {
            guard words[value] ?? index == index else
            {
               throw ManifestError("\(where_): the word \(JsonText.repr(value)) names two values (a trigger, an item " +
                                   "or another context value); rename one")
            }

            words[value] = index
         }
      }

      for (word, value) in words.entries
      {
         let shown = JsonText.repr(word)

         guard !ranges.contains(word) else
         {
            guard !word.hasPrefix(WhenScope.ITEM_PREFIX), !GrowthRules.TRIGGERS.contains(word) else
            {
               throw ManifestError("\(where_): the word \(shown) is also an input name; rename that role or field")
            }

            // An item's bare word may be an input's: item.NAME still names the item.
            continue
         }

         guard constants[word] ?? value == value else
         {
            throw ManifestError("\(where_): the word \(shown) is also a ruleset constant")
         }

         constants[word] = value
      }
   }
}
