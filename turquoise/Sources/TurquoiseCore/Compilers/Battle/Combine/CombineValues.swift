/// The values the expressions over several creatures read, for a preview (parts of the engine's
/// tools/battlec/combine.py).
struct CombineValues
{
   private static let HELD_KEY = "held"

   let battle: CompiledBattle

   /// Values of the structure's own context, and of the game's flags and variables.
   let context: [String: Json]
   let game: [String: Int]

   var combine: BattleCombine { battle.combine }

   /// Whether something given is an item; a creature may hold one, so it has a species too.
   static func is_item(_ given: JsonObject) -> Bool { given.has(CombineRecord.ITEM_KEY) && !given.has("species") }

   /// The number of a given item.
   func item(_ given: JsonObject) throws -> Int
   {
      let item = given[CombineRecord.ITEM_KEY]

      guard let name = item.text else
      {
         return item.whole ?? 0
      }

      guard let index = battle.names["items"].firstIndex(of: name) else
      {
         throw DocumentError("\(CombineRecord.ITEM_KEY): \(JsonText.repr(name)) is not an item")
      }

      return index + 1
   }

   /// A species' number, base stage, first type and the types it has.
   func species(_ index: Int) -> [String: Int]
   {
      let types = battle.species[index].types
      let has = battle.names["types"].enumerated().map { (CombineScope.has_type_word($1), types.contains($0) ? 1 : 0) }
      let parts = zip(CombineScope.INPUT_PARTS, [index + 1, combine.base[index] + 1, types[0]])
      return Dictionary(parts + has) { $1 }
   }

   /// What a condition over one creature reads.
   func creature(_ given: JsonObject) throws -> [String: Int]
   {
      let creature = CreaturePreview(battle, given)
      let own = try creature.field_values(game: game, context: context)

      // A name the growth conditions have keeps its meaning.
      let growth = try creature.condition_values(FieldRules.LEAD_TRIGGER, context: context)
      return species(try creature.species_place()).merging(own) { $1 }.merging(growth) { $1 }
   }

   /// A species' values under a word before each: a pick's candidate, or the result.
   func species(_ index: Int, under prefix: String) -> [String: Int]
   {
      let fields = battle.species_fields.map { ($0.name, battle.species[index].fields[$0.name] ?? 0) }
      let values = species(index).merging(fields) { $1 }
      return Dictionary(uniqueKeysWithValues: values.map { ("\(prefix).\($0)", $1) })
   }

   /// The result's values before it is known: all 0.
   func unknown_result() -> [String: Int]
   {
      let names = CombineScope.INPUT_PARTS + battle.names["types"].map(CombineScope.has_type_word) +
                  battle.species_fields.map(\.name)
      return Dictionary(names.map { ("\(CombineScope.RESULT).\($0)", 0) }) { $1 }
   }

   /// The structure's own values within their ranges.
   private func context_values() throws -> [(String, Int)]
   {
      return try battle.transform.transformation.contexts.map { own in
         let given = context[own.name]

         guard let name = given?.text else
         {
            return (own.name, own.range.clamp(given?.whole ?? own.default))
         }

         guard let value = own.values.firstIndex(of: name) else
         {
            throw DocumentError("\(own.name) has no value \(JsonText.repr(name))")
         }

         return (own.name, own.range.clamp(value))
      }
   }

   /// Everything a method's own expressions read.
   func inputs(_ method: CombineMethod, _ given: [JsonObject]) throws -> [String: Int]
   {
      return try inputs(roles: method.roles, records: method.records, given)
   }

   /// Everything expressions over some named inputs read.
   /// - Parameter records: each input's place among the creatures; nil is an item's.
   func inputs(roles: [String], records: [Int?], _ given: [JsonObject]) throws -> [String: Int]
   {
      let read = combine.scope?.kinds.filter { $0.value == .creature }.map(\.key) ?? []
      var values: [String: Int] = [:]
      var levels: [Int] = []
      var kinds: [Int] = []

      for (index, role) in roles.enumerated()
      {
         let record = given.indices.contains(index) ? given[index] : nil

         guard records[index] != nil else
         {
            values["\(role).\(CombineRecord.ITEM_KEY)"] = try record.map(item) ?? 0
            continue
         }

         let own = try record.map(creature) ?? [:]
         read.forEach { values["\(role).\($0)"] = own[$0] ?? 0 }
         CombineScope.INPUT_PARTS.forEach { values["\(role).\($0)"] = 0 }
         battle.species_fields.forEach { values["\(role).\($0.name)"] = 0 }

         if let record
         {
            let place = try CreaturePreview(battle, record).species_place()
            let prefix = "\(role).\(CombineScope.HAS_TYPE_PREFIX)"
            let parts = species(place, under: role).filter { !$0.key.hasPrefix(prefix) }
            values.merge(parts) { $1 }
            levels.append(own["level"] ?? 1)
            kinds.append(place)
         }
      }

      values[CombineScope.COUNT_INPUT] = kinds.count
      let sum = levels.reduce(0, +)
      let is_same = kinds.first.map { first in kinds.allSatisfy { $0 == first } } == true
      let aggregates = [sum, levels.isEmpty ? 0 : sum / levels.count, levels.min() ?? 0, levels.max() ?? 0,
                        is_same ? 1 : 0]
      zip(CombineScope.AGGREGATES, aggregates).forEach { values[$0] = $1 }
      try context_values().forEach { values[$0] = $1 }
      battle.field_actions.refs.forEach { values[$0.input] = game[$0.input] ?? 0 }
      return values
   }

   func value(_ expression: Int, _ values: [String: Int]) throws -> Int { try combine.exprs.value(expression, values) }

   /// Whether a condition over one creature holds.
   func holds(_ rule: Int, _ values: [String: Int]) throws -> Bool
   {
      return try battle.transform.rules[rule].holds(values)
   }

   /// How many of its item the bag holds, where a preview says so.
   static func held(_ given: JsonObject) -> Int? { given.integer(HELD_KEY) }
}
