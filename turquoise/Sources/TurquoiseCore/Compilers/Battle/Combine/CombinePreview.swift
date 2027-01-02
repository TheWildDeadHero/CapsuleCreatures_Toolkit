/// What a combination would give, without its random parts (the previews of the engine's tools/battlec/combine.py). A
/// creature is given as a record (see `CreaturePreview`), an item as {"item": NAME, "held": how many the bag has}.
public struct CombinePreview
{
   /// The most results a method offers at once.
   public static let MAX_OPTIONS = 16

   /// Why a combination is refused.
   public enum Status: String
   {
      case ok
      case wrong_count
      case unfit
      case incompatible
      case refused
      case bad_input
      case not_enough
   }

   /// One result a combination may give.
   public struct Option: Equatable
   {
      /// The rule it comes from.
      public let rule: Int

      /// The species, or the group a draw takes one of.
      public let species: String?
      public let group: Int?
      public let level: Int
      public let fee: Int
      public let weight: Int

      /// Whether it only comes by chance.
      public let chance: Bool

      /// What the group is called.
      public internal(set) var group_name: String?
   }

   /// What a combination gives.
   public struct Result
   {
      public internal(set) var status = Status.ok

      /// The slot that is refused.
      public internal(set) var slot: Int?

      /// How many of its item each slot takes; 0 for a creature.
      public internal(set) var quantities: [Int] = []

      /// The rule, and what it gives: a species, or a group a draw takes one of.
      public internal(set) var rule: Int?
      public internal(set) var species: String?
      public internal(set) var group: Int?
      public internal(set) var group_name: String?
      public internal(set) var level = 0
      public internal(set) var odds = 0
      public internal(set) var fee = 0

      /// Whether a chance decides, and the rules that come by chance.
      public internal(set) var chance = false
      public internal(set) var chances: [Int] = []
      public internal(set) var options: [Option] = []
   }

   /// What a rule gives: a species, one drawn from some, or every one of some.
   private enum Outcome
   {
      case species(Int)
      case drawn(group: Int, pool: [Int])
      case every([Int])
   }

   let values: CombineValues
   let method: CombineMethod
   private let index: Int
   private var battle: CompiledBattle { values.battle }

   init(_ battle: CompiledBattle, _ name: String, context: [String: Json] = [:], game: [String: Int] = [:]) throws
   {
      let methods = battle.combine.methods

      guard let index = methods.firstIndex(where: { $0.name == name }) else
      {
         throw DocumentError("no combination method \(JsonText.repr(name)) " +
                             "(\(BattleChecks.listed(methods.map(\.name))))")
      }

      values = CombineValues(battle: battle, context: context, game: game)
      method = methods[index]
      self.index = index
   }

   // -- what the inputs are ------------------------------------------------------------------------------------------

   /// What was read of the inputs.
   private struct Inputs
   {
      /// Each input's item (0 for a creature), its values and its species.
      let items: [Int]
      let creatures: [[String: Int]]
      let kinds: [Int?]

      /// What the method's expressions read.
      let values: [String: Int]
   }

   /// The slot that refuses its input by kind or condition.
   private func unfit_slot(_ items: [Int], _ creatures: [[String: Int]]) throws -> Int?
   {
      return try items.indices.first { slot in
         let take = method.takes[slot]
         let condition = method.slots[slot]

         return try take.is_item && !take.any && !take.items.contains(items[slot]) ||
                condition != CombineExpressions.NO_EXPR && !values.holds(condition, creatures[slot])
      }
   }

   /// Reads how many of its item each slot takes; the slot that has not enough is refused.
   private func read_quantities(_ given: [JsonObject], _ inputs: Inputs, _ result: inout Result) throws
   {
      for (slot, item) in inputs.items.enumerated()
      {
         let quantity = method.takes[slot].quantity
         let wanted = quantity == CombineExpressions.NO_EXPR ? 1 : try values.value(quantity, inputs.values)
         result.quantities.append(item == 0 ? 0 : max(1, min(CombineMethod.MAX_QUANTITY, wanted)))

         // Slots that take one item share what there is of it.
         let needed = zip(result.quantities, inputs.items).filter { $1 == item }.reduce(0) { $0 + $1.0 }

         if item != 0, needed > CombineValues.held(given[slot]) ?? needed
         {
            (result.status, result.slot) = (.not_enough, slot)
            return
         }
      }
   }

   // -- numbers of a result ------------------------------------------------------------------------------------------

   private func clamped(_ value: Int) -> Int { max(0, min(RulesetLanguage.COMBINE_VALUE_MAX, value)) }

   /// Runs the pipeline of the odds or the fee.
   private func piped(_ pipeline: String, _ output: String, _ value: Int, _ inputs: [String: Int],
                      result_level: Int = 1) throws -> Int
   {
      var given = ["method": index, "result_level": result_level, "value": value,
                   "same_species": inputs["same_species"] ?? 0]
      ["count", "level_min", "level_max", "level_avg"].forEach { given[$0] = max(1, inputs[$0] ?? 0) }
      return try battle.pipelines.run(pipeline, given, roll: BoundRuleset.fixed_roll(0)).outputs[output] ?? 0
   }

   /// The level of a result, or of one that is not known.
   func level(of species: Int?, _ inputs: [String: Int]) throws -> Int
   {
      let result = species.map { values.species($0, under: CombineScope.RESULT) } ?? values.unknown_result()
      return max(1, min(battle.rules.level_max, try values.value(method.level, inputs.merging(result) { $1 })))
   }

   private func fee(of species: Int, level: Int, _ inputs: [String: Int]) throws -> Int
   {
      var read = inputs.merging(values.species(species, under: CombineScope.RESULT)) { $1 }
      read["\(CombineScope.RESULT).level"] = level
      return try piped("combine_fee", "fee", clamped(values.value(method.fee, read)), inputs, result_level: level)
   }

   /// The level and the fee of what a rule gives; for a draw the highest fee.
   private func price(_ outcome: Outcome, _ inputs: [String: Int]) throws -> (level: Int, fee: Int)
   {
      let has_fee = method.fee != CombineExpressions.NO_EXPR

      switch outcome
      {
         case .species(let species):
            let level = try level(of: species, inputs)
            return (level, has_fee ? try fee(of: species, level: level, inputs) : 0)

         case .drawn(_, let pool), .every(let pool):
            let fees = has_fee ? try pool.map { try fee(of: $0, level: level(of: $0, inputs), inputs) } : []
            return (try level(of: nil, inputs), fees.max() ?? 0)
      }
   }

   private func option(_ outcome: Outcome, rule: Int, is_sure: Bool, _ inputs: [String: Int]) throws -> Option
   {
      let (level, fee) = try price(outcome, inputs)
      var (species, group): (Int?, Int?)

      switch outcome
      {
         case .species(let index):
            species = index

         case .drawn(let drawn, _):
            group = drawn

         case .every:
            break
      }

      // A draw is weighed before it is made, so the result reads 0.
      let weight = method.rules[rule].weight
      var read = species.map { values.species($0, under: CombineScope.RESULT) } ?? values.unknown_result()
      read["\(CombineScope.RESULT).level"] = species == nil ? 0 : level
      let weighed = weight == CombineExpressions.NO_EXPR ? 1 : try values.value(weight, inputs.merging(read) { $1 })

      return Option(rule: rule, species: species.map { battle.species[$0].name }, group: group, level: level, fee: fee,
                    weight: max(0, min(CombineRule.MAX_WEIGHT, weighed)), chance: !is_sure)
   }

   // -- the rules ----------------------------------------------------------------------------------------------------

   private func fits(_ matcher: CombineRule.Matcher, _ slot: Int, _ inputs: Inputs) throws -> Bool
   {
      let kind = CombineRule.MATCHER_KINDS[matcher.kind]

      if kind == CombineMethod.ANY_MATCHER
      {
         return true
      }

      guard let index = inputs.kinds[slot], kind != CombineRecord.ITEM_KEY else
      {
         return kind == CombineRecord.ITEM_KEY && inputs.kinds[slot] == nil && inputs.items[slot] == matcher.value
      }

      let species = battle.species[index]

      switch kind
      {
         case "when":
            return try values.holds(matcher.value, inputs.creatures[slot])

         case "species":
            return index == matcher.value

         case "type":
            return species.types[0] == matcher.value

         default:
            return species.fields[battle.species_fields[matcher.field].name] == matcher.value
      }
   }

   /// Whether the inputs match a recipe in some order.
   private func matches(_ recipe: [CombineRule.Matcher], _ inputs: Inputs) throws -> Bool
   {
      func place(_ slot: Int, _ left: [CombineRule.Matcher]) throws -> Bool
      {
         return try slot == inputs.kinds.count || left.indices.contains { index in
            var rest = left
            return try fits(rest.remove(at: index), slot, inputs) && place(slot + 1, rest)
         }
      }

      return try recipe.count == inputs.kinds.count && place(0, recipe)
   }

   private func group(of species: Int, _ table: CombineTable) -> Int
   {
      let entry = battle.species[species]
      return table.key == CombineTable.TYPE_KEY ? entry.types[0] : entry.fields[table.key] ?? 0
   }

   /// What a table's rule gives.
   private func picked(_ rule: CombineRule, _ inputs: Inputs) throws -> Outcome?
   {
      let table = method.table(rule.table!)
      let pick = rule.pick!
      let pair = table.inputs.map { place in
         inputs.kinds.indices.contains(place) ? inputs.kinds[place].map { group(of: $0, table) } : nil
      }

      let cell = table.cells.first {
         ($0.a, $0.b) == (pair[0], pair[1]) || table.symmetric && ($0.b, $0.a) == (pair[0], pair[1])
      }

      let order = pick.order == BattleChecks.NONE8 ? nil : battle.species_fields[pick.order].name
      let places = battle.species.indices.filter { self.group(of: $0, table) == cell?.value }.map { index in
         (order.map { battle.species[index].fields[$0] ?? 0 } ?? index, index)
      }
      let members = places.sorted { $0 < $1 }.map { $0.1 }

      guard let cell, !members.isEmpty else
      {
         return nil
      }

      var (pool, choice) = (try members.filter { index in
         guard pick.where != CombineExpressions.NO_EXPR else
         {
            return true
         }

         let read = inputs.values.merging(values.species(index, under: CombineScope.CANDIDATE)) { $1 }
         return try values.value(pick.where, read) != 0
      }, pick.choose)

      if pool.isEmpty
      {
         guard pick.else != CombineRule.PICK_ELSE[0] else
         {
            return nil
         }

         (pool, choice) = (members, pick.else)
      }

      switch choice
      {
         case "random" where pool.count > 1:
            return .drawn(group: cell.value, pool: pool)

         case CombineRule.EVERY:
            return .every(pool)

         case "last":
            return .species(pool.last!)

         default:
            return .species(pool[0])
      }
   }

   private func outcome(_ rule: CombineRule, _ inputs: Inputs) throws -> Outcome?
   {
      switch rule.kind
      {
         case "recipe":
            return try matches(rule.matchers, inputs) ? .species(rule.result) : nil

         case "expression":
            let value = try values.value(rule.expr, inputs.values)
            return (1...battle.species.count).contains(value) ? .species(value - 1) : nil

         default:
            return try picked(rule, inputs)
      }
   }

   /// Adds a result to those offered: a species once, by the first rule that gives it, where a sure one replaces one by
   /// chance; none without weight.
   private static func add(_ option: Option, to options: inout [Option])
   {
      guard option.weight != 0 else
      {
         return
      }

      if let species = option.species, let known = options.firstIndex(where: { $0.species == species })
      {
         if options[known].chance, !option.chance
         {
            options[known] = option
         }
      }
      else if options.count < MAX_OPTIONS
      {
         options.append(option)
      }
   }

   /// What a method that offers its results gives, as far as it is known without a draw or a choice.
   private func settle(_ result: inout Result, _ inputs: [String: Int]) throws
   {
      let options = result.options

      guard !options.isEmpty else
      {
         result.status = .refused
         return
      }

      let is_heavier = { (first: Int, second: Int) in
         (options[first].weight, -first) > (options[second].weight, -second)
      }
      var known = options.count == 1 && !options[0].chance ? 0 : nil

      if method.result_chooser == "best"
      {
         known = options.indices.filter { !options[$0].chance }.max { is_heavier($1, $0) }
      }

      var possible = options

      if let known
      {
         let best = options[known]
         (result.rule, result.species, result.group) = (best.rule, best.species, best.group)
         (result.level, result.fee) = (best.level, best.fee)

         // A heavier one that comes by chance may come instead.
         possible = options.indices.filter { options[$0].chance && is_heavier($0, known) }.map { options[$0] }
      }
      else
      {
         result.level = try level(of: nil, inputs)
      }

      result.chance = possible.contains(where: \.chance)
      result.fee = max(result.fee, possible.map(\.fee).max() ?? 0)
   }

   /// Reads the rules in their order.
   private func read_rules(_ inputs: Inputs, _ result: inout Result) throws
   {
      var uncertain_fee = 0

      for (index, rule) in method.rules.enumerated()
      {
         let holds = try rule.when == CombineExpressions.NO_EXPR || values.value(rule.when, inputs.values) != 0
         let chance = !holds ? 0 : rule.chance == CombineExpressions.NO_EXPR
            ? rule.out_of : try values.value(rule.chance, inputs.values)

         guard chance > 0, let found = try outcome(rule, inputs) else
         {
            continue
         }

         let is_sure = chance >= rule.out_of
         result.chances += is_sure ? [] : [index]
         var outcomes = [found]

         if method.offers, case .every(let pool) = found
         {
            outcomes = pool.map(Outcome.species)
         }

         for outcome in outcomes
         {
            CombinePreview.add(try option(outcome, rule: index, is_sure: is_sure, inputs.values), to: &result.options)
         }

         guard !method.offers else
         {
            continue
         }

         let (level, fee) = try price(found, inputs.values)

         guard is_sure else
         {
            result.chance = true
            uncertain_fee = max(uncertain_fee, fee)
            continue
         }

         (result.rule, result.level, result.fee) = (index, level, max(fee, uncertain_fee))

         switch found
         {
            case .species(let species):
               result.species = battle.species[species].name

            case .drawn(let group, _):
               result.group = group

            case .every:
               break
         }

         return
      }

      if method.offers
      {
         try settle(&result, inputs.values)
      }
      else if result.chance
      {
         // Only rules with a chance match: the draw gives one of them, or a refusal.
         (result.level, result.fee) = (try level(of: nil, inputs.values), uncertain_fee)
      }
      else
      {
         result.status = .refused
      }
   }

   // -- the combination ----------------------------------------------------------------------------------------------

   /// What the inputs give.
   func result(_ given: [JsonObject]) throws -> Result
   {
      var result = Result()

      guard (method.min...method.max).contains(given.count) else
      {
         result.status = .wrong_count
         return result
      }

      guard zip(method.takes, given).allSatisfy({ $0.is_item == CombineValues.is_item($1) }) else
      {
         result.status = .bad_input
         return result
      }

      let items = try zip(method.takes, given).map { $0.is_item ? try values.item($1) : 0 }
      let creatures = try zip(items, given).map { $0 == 0 ? try values.creature($1) : [:] }

      if let slot = try unfit_slot(items, creatures)
      {
         (result.status, result.slot) = (.unfit, slot)
         return result
      }

      let inputs = Inputs(items: items, creatures: creatures,
                          kinds: try zip(items, given).map {
                             $0 == 0 ? try CreaturePreview(battle, $1).species_place() : nil
                          }, values: try values.inputs(method, given))
      try read_quantities(given, inputs, &result)

      guard result.status == .ok else
      {
         return result
      }

      result.odds = try method.odds == CombineExpressions.NO_EXPR
         ? 1 : piped("combine_odds", "odds", clamped(values.value(method.odds, inputs.values)), inputs.values)

      guard result.odds > 0 else
      {
         result.status = .incompatible
         return result
      }

      try read_rules(inputs, &result)
      return result
   }
}
