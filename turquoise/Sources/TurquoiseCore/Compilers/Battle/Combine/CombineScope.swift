/// What the expressions over several creatures read: the creatures by their slots' names, sums over them, the game's
/// values and the words.
public struct CombineScope
{
   public static let AGGREGATES = ["level_sum", "level_avg", "level_min", "level_max", "same_species"]
   public static let COUNT_INPUT = "count"
   public static let INPUT_PARTS = ["species", "base", "type"]
   public static let CANDIDATE = "cand"
   public static let RESULT = "result"
   public static let SPECIES_WORD = "sp."
   public static let TYPE_WORD = "type."
   public static let HAS_TYPE_PREFIX = "has_type."
   public static let ENTRY = "entry"
   public static let ENTRY_PARTS = ["value", "best", "sum", "count", "own"]

   /// What a nursery's own expressions read.
   public static let STAY_RECORD = "held"
   public static let STAY_PARTS = ["level", "levels_gained", "count", "slot"]

   /// What an expression is for, which adds to what it reads.
   enum Use
   {
      case base
      case pick
      case level
      case fee
      case entry
   }

   /// What every method of a structure shares.
   struct Content
   {
      let species: [BattleSpecies.Species]
      let fields: [SpeciesFields.Field]
      let types: [String]
      let moves: [String]
      let passives: [String]
      let items: [String]
      let contexts: [GrowthContext]
      let level_max: Int

      /// The ranges of a creature's species, base stage and first type.
      func parts(missing: Bool) -> [(String, ValueRange)]
      {
         let species = ValueRange(missing ? 0 : 1, self.species.count)
         return Array(zip(INPUT_PARTS, [species, species, ValueRange(0, max(types.count - 1, 0))]))
      }
   }

   let where_: String
   let roles: [String]
   private let item_roles: Set<String>

   /// What a condition over one creature reads.
   private let record: WhenScope
   private let type_words: Set<String>

   private(set) var ranges: [String: ValueRange] = [:]
   private(set) var constants: [String: Int]

   /// What a pick, a level, a fee and a list's amount read besides.
   private var candidate: [String: ValueRange] = [:]
   private var result: [String: ValueRange] = [:]
   private let result_level: ValueRange
   private var entry: [String: ValueRange] = [:]

   /// The most creatures the method takes.
   private let most_records: Int

   /// The word that asks for one of a creature's types.
   public static func has_type_word(_ name: String) -> String
   {
      return HAS_TYPE_PREFIX + BattleChecks.identifier(name).lowercased()
   }

   private static func word(_ prefix: String, _ name: String) -> String
   {
      return prefix + BattleChecks.identifier(name).lowercased()
   }

   /// What a condition over one creature reads: a growth condition's inputs, its moves, passive and types, and the
   /// game.
   static func requirement(_ when: WhenScope, _ content: Content, _ refs: [FieldActions.GameReference]) -> WhenScope
   {
      var made = when

      for move in content.moves
      {
         made.add_free(FieldActions.move_word(move), FieldActions.FLAG_RANGE, .creature)
      }

      made.add_free(FieldActions.PASSIVE_INPUT, ValueRange(0, content.passives.count), .creature)

      for reference in refs
      {
         made.add_free(reference.input, reference.range, .game)
      }

      for (part, range) in content.parts(missing: false)
      {
         made.add_free(part, range)
      }

      for type in content.types
      {
         made.add_free(has_type_word(type), FieldActions.FLAG_RANGE, .creature)
      }

      let numbered = { (names: [String], prefix: String, first: Int) in
         names.enumerated().map { (word(prefix, $1), $0 + first) }
      }

      let words = numbered(content.passives, FieldActions.PASSIVE_PREFIX, 1) +
                  numbered(content.species.map(\.name), SPECIES_WORD, 1) + numbered(content.types, TYPE_WORD, 0) +
                  content.fields.flatMap { field in field.values.enumerated().map { ("\(field.name).\($1)", $0) } }

      // The last of two equal words counts, as in the engine.
      for (word, value) in OrderedMap(words).entries
      {
         made.add_free(word: word, value)
      }

      return made
   }

   /// Makes the scope of a method.
   /// - Parameter records: each slot's place among the creatures; nil is an item's slot.
   init(roles: [String], records: [Int?], fewest: Int, _ when: WhenScope, record: WhenScope, _ content: Content,
        _ where_: String) throws
   {
      self.where_ = where_
      self.roles = roles
      self.record = record
      item_roles = Set(zip(roles, records).filter { $1 == nil }.map(\.0))
      type_words = Set(content.types.map(CombineScope.has_type_word))
      constants = when.constants
      most_records = records.count { $0 != nil }
      result_level = ValueRange(1, content.level_max)

      for role in roles
      {
         try add_role(role, when, content)
      }

      let least = records.prefix(fewest).count { $0 != nil }
      try add(CombineScope.COUNT_INPUT, ValueRange(least, most_records))

      for aggregate in CombineScope.AGGREGATES
      {
         let top = aggregate == "level_sum" ? content.level_max * most_records
                                            : aggregate == "same_species" ? 1 : content.level_max
         try add(aggregate, ValueRange(0, top))
      }

      for context in content.contexts
      {
         try add(context.name, context.range)
      }

      try add_words(content)

      for (part, range) in content.parts(missing: false)
      {
         candidate["\(CombineScope.CANDIDATE).\(part)"] = range
         result["\(CombineScope.RESULT).\(part)"] = range
      }

      for field in content.fields
      {
         candidate["\(CombineScope.CANDIDATE).\(field.name)"] = ValueRange(0, field.max)
         result["\(CombineScope.RESULT).\(field.name)"] = ValueRange(0, field.max)
      }
   }

   private mutating func add_role(_ role: String, _ when: WhenScope, _ content: Content) throws
   {
      guard !item_roles.contains(role) else
      {
         return try add("\(role).\(CombineRecord.ITEM_KEY)", ValueRange(0, content.items.count))
      }

      // One element of several is only added when an expression reads it.
      for (input, part) in when.roles.values.flatMap({ $0 }) where [.whole, .high, .low].contains(part)
      {
         try add("\(role).\(input)", when.ranges[input]!)
      }

      for (part, range) in content.parts(missing: true)
      {
         try add("\(role).\(part)", range)
      }

      for field in content.fields
      {
         try add("\(role).\(field.name)", ValueRange(0, field.max))
      }
   }

   private mutating func add_words(_ content: Content) throws
   {
      for (index, species) in content.species.enumerated()
      {
         try add(word: CombineScope.word(CombineScope.SPECIES_WORD, species.name), index + 1)
      }

      for (index, type) in content.types.enumerated()
      {
         try add(word: CombineScope.word(CombineScope.TYPE_WORD, type), index)
      }

      for field in content.fields
      {
         for (index, value) in field.values.enumerated()
         {
            try add(word: "\(field.name).\(value)", index)
         }
      }

      for (word, value) in record.constants where ranges[word] == nil && constants[word] == nil
      {
         constants[word] = value
      }
   }

   /// Adds an input; a second one of a name is refused.
   mutating func add(_ name: String, _ range: ValueRange) throws
   {
      guard ranges[name] == nil else
      {
         throw ManifestError("\(where_): \(JsonText.repr(name)) names two inputs (a record role and a species field, " +
                             "or a part); rename one")
      }

      ranges[name] = range
   }

   /// Adds an input in place of another of its name.
   mutating func set(_ name: String, _ range: ValueRange) { ranges[name] = range }

   private mutating func add(word: String, _ value: Int) throws
   {
      guard ranges[word] == nil else
      {
         return
      }

      guard constants[word] ?? value == value else
      {
         throw ManifestError("\(where_): the word \(JsonText.repr(word)) names two values; rename one")
      }

      constants[word] = value
   }

   /// Says what the entries of the list are whose amount is read next.
   mutating func set_entry(values: ValueRange, top: Int) throws
   {
      guard !roles.contains(CombineScope.ENTRY) else
      {
         throw ManifestError("\(where_): a method with lists has no slot role '\(CombineScope.ENTRY)' (a list's " +
                             "amount reads \(CombineScope.ENTRY).*)")
      }

      let ranges = [values, ValueRange(0, top), ValueRange(0, top * most_records), ValueRange(0, most_records),
                    ValueRange(0, top)]
      entry = Dictionary(uniqueKeysWithValues: zip(CombineScope.ENTRY_PARTS.map { "\(CombineScope.ENTRY).\($0)" },
                                                   ranges))
   }

   /// An input that is only added for the expressions that read it: every slot has too many of them.
   private func rare_input(_ name: String, _ use: Use) -> ValueRange?
   {
      let mark = name.firstIndex(of: ".")!
      let (head, tail) = (String(name[..<mark]), String(name[name.index(after: mark)...]))

      if item_roles.contains(head)
      {
         return nil
      }

      if roles.contains(head)
      {
         return record.kinds[tail] == .creature ? record.ranges[tail] : nil
      }

      if FieldActions.GAME_REF_KINDS.contains(head) && record.kinds[name] == .game
      {
         return record.ranges[name]
      }

      let is_known = head == CombineScope.CANDIDATE && use == .pick ||
                     head == CombineScope.RESULT && [.level, .fee, .entry].contains(use)
      return type_words.contains(tail) && is_known ? FieldActions.FLAG_RANGE : nil
   }

   /// What an expression reads.
   func view(_ use: Use, _ text: String) -> [String: ValueRange]
   {
      var found = ranges

      if use == .pick
      {
         found.merge(candidate) { $1 }
      }
      else if use != .base
      {
         found.merge(result) { $1 }
      }

      if use == .fee || use == .entry
      {
         found["\(CombineScope.RESULT).level"] = result_level
      }

      if use == .entry
      {
         found.merge(entry) { $1 }
      }

      for name in DottedNames.found(in: text) where found[name] == nil && constants[name] == nil
      {
         found[name] = rare_input(name, use)
      }

      return found
   }
}
