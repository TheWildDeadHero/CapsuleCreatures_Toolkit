/// A battle's species (parts of the engine's tools/battlec/content.py).
public enum BattleSpecies
{
   public static let MAX_LEARNSET = 255
   public static let DEFAULT_EXP_YIELD = 0

   /// Most moves a species learns at one level.
   public static let MAX_LEARN_PER_LEVEL = 4

   private static let KEYS: Set = ["name", "types", "base", "passives", "growth", "exp_yield", "front", "back",
                                   "learnset", "fields", "transforms", "forms", "teachable", "combine_moves",
                                   "unowned_items"]

   /// A move a species learns.
   public struct Learnt: Equatable
   {
      public let level: Int
      public let move: Int
   }

   /// A species.
   public struct Species
   {
      public let name: String
      public let text: [Int]
      public let key: Int

      /// The moves it can be taught; nil when the species does not list them.
      public let teachable: [Int]?

      public let front: Int
      public let back: Int
      public let base: [Int]
      public let types: [Int]
      public let passives: [Int]
      public let growth: Int
      public let exp_yield: Int
      public let learnset: [Learnt]
      public let fields: OrderedMap<String, Int>
   }

   /// What the species' checks read.
   struct Context
   {
      let types: BattleNames
      let moves: BattleNames
      let passives: BattleNames
      let growth_names: [String]
      let level_max: Int
      let stat_names: [String]
      let types_per_species: Int
      let passive_slots: [SpeciesFields.PassiveSlot]
      let fields: [SpeciesFields.Field]
      let texts: BattleTexts
   }

   /// Reads the species, sorted by key.
   static func species(_ entries: [Json], _ context: Context, _ where_: String) throws -> [Species]
   {
      let found = try entries.enumerated().map { index, value in
         let name = value.object.map { $0["name"].words } ?? ""
         return try species(value, context, "\(where_): species[\(index)] (\(name))")
      }.enumerated().sorted { ($0.element.key, $0.offset) < ($1.element.key, $1.offset) }.map(\.element)

      if let (a, b) = zip(found, found.dropFirst()).first(where: { $0.key == $1.key })
      {
         throw ManifestError("\(where_): species \(JsonText.repr(a.name)) and \(JsonText.repr(b.name)) have the same " +
                             "key")
      }

      return found
   }

   private static func species(_ value: Json, _ context: Context, _ where_: String) throws -> Species
   {
      let entry = try BattleChecks.keys(value, KEYS, where_)
      let most_types = context.types_per_species

      guard let types = entry.get("types", missing: []).array, (1...max(1, most_types)).contains(types.count) else
      {
         throw ManifestError("\(where_).types: 1 to \(most_types) types (chart.types_per_species)")
      }

      let type_ids = try types.items.map { try context.types.number($0, "\(where_).types") }

      guard let base = entry.array("base"), base.count == context.stat_names.count else
      {
         throw ManifestError("\(where_).base: \(context.stat_names.count) base stats " +
                             "(\(context.stat_names.joined(separator: " ")))")
      }

      let base_values = try base.items.map { try BattleChecks.integer($0, 1, BattleChecks.U16_MAX, "\(where_).base") }
      let passives = try self.passives(entry, context, where_)

      guard let growth = entry.text("growth").flatMap(context.growth_names.firstIndex) else
      {
         throw ManifestError("\(where_).growth: one of \(BattleChecks.listed(context.growth_names))")
      }

      let learnset = try self.learnset(entry, context, where_)
      let fields = try self.fields(entry, context.fields, where_)
      let teachable = try self.teachable(entry["teachable"], context, where_)
      let name = entry.text("name") ?? ""
      let key = Int(try Manifests.asset_key("species", name, where_))
      let picture = { (key: String) in
         entry[key].is_truthy ? try SequenceValue.asset(entry[key], "\(where_).\(key)") : 0
      }

      return Species(name: name, text: try context.texts.text(entry["name"], "\(where_).name"), key: key,
                     teachable: teachable, front: try picture("front"), back: try picture("back"), base: base_values,
                     types: padded(type_ids, TypeChart.MAX_TYPES_PER), passives: passives, growth: growth,
                     exp_yield: try BattleChecks.integer(entry.get("exp_yield", missing: .int(DEFAULT_EXP_YIELD)), 0,
                                                         BattleChecks.U16_MAX, "\(where_).exp_yield"),
                     learnset: learnset, fields: fields)
   }

   private static func padded(_ values: [Int], _ count: Int) -> [Int]
   {
      return values + Array(repeating: BattleChecks.NONE8, count: count - values.count)
   }

   private static func passives(_ entry: JsonObject, _ context: Context, _ where_: String) throws -> [Int]
   {
      let slots = context.passive_slots

      guard let passives = entry.get("passives", missing: []).array, passives.count <= slots.count else
      {
         throw ManifestError("\(where_).passives: up to \(slots.count), one per passive slot " +
                             "(\(BattleChecks.listed(slots.map(\.name))); structure passive_slots)")
      }

      return padded(try passives.items.map {
         $0.is_null ? BattleChecks.NONE8 : try context.passives.number($0, "\(where_).passives")
      }, slots.count)
   }

   private static func learnset(_ entry: JsonObject, _ context: Context, _ where_: String) throws -> [Learnt]
   {
      let found = try entry.sequence("learnset", where_).enumerated().map { index, value in
         let place = "\(where_).learnset[\(index)]"

         guard let pair = value.array, pair.count == BattleChecks.PAIR else
         {
            throw ManifestError("\(place): [level, move]")
         }

         return Learnt(level: try BattleChecks.integer(pair[0], 1, context.level_max, place),
                       move: try context.moves.number(pair[1], place))
      }.enumerated().sorted { ($0.element.level, $0.offset) < ($1.element.level, $1.offset) }.map(\.element)

      let crowded = Dictionary(grouping: found.filter { $0.level > 1 }, by: \.level)
                       .filter { $1.count > MAX_LEARN_PER_LEVEL }.keys.min()

      if let crowded
      {
         throw ManifestError("\(where_).learnset: at most \(MAX_LEARN_PER_LEVEL) moves at one level (\(crowded))")
      }

      guard !found.isEmpty else
      {
         throw ManifestError("\(where_): needs at least one learnset move")
      }

      guard found.count <= MAX_LEARNSET else
      {
         throw ManifestError("\(where_): at most \(MAX_LEARNSET) learnset entries")
      }

      return found
   }

   private static func fields(_ entry: JsonObject, _ declared: [SpeciesFields.Field],
                              _ where_: String) throws -> OrderedMap<String, Int>
   {
      guard let given = entry.get("fields", missing: .object(JsonObject())).object else
      {
         throw ManifestError("\(where_).fields: an object {species field: value}")
      }

      if let unknown = given.keys.first(where: { name in !declared.contains { $0.name == name } })
      {
         let known = declared.isEmpty ? "none declared" : BattleChecks.listed(declared.map(\.name))
         throw ManifestError("\(where_).fields.\(unknown): not a species field of the structure (\(known); " +
                             "species_fields)")
      }

      return OrderedMap(try declared.map { field in
         let place = "\(where_).fields.\(field.name)"
         let value = try SpeciesFields.field_value(given.get(field.name, missing: .int(field.default)), field.name,
                                                   field.values, place)
         return (field.name, try BattleChecks.integer(value, 0, field.max, place))
      })
   }

   private static func teachable(_ value: Json, _ context: Context, _ where_: String) throws -> [Int]?
   {
      guard !value.is_null else
      {
         return nil
      }

      guard let moves = value.array, Set(moves.texts).count == moves.texts.count else
      {
         throw ManifestError("\(where_).teachable: a list of move names (each once)")
      }

      return try moves.items.map { try context.moves.number($0, "\(where_).teachable") }.sorted()
   }
}
