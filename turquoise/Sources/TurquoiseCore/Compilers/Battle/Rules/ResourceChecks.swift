/// Checks that the pools fit their formulas, the record and the moves' costs (the engine's tools/battlec/resources.py).
struct ResourceChecks
{
   typealias Resource = BattleResources.Resource

   let resources: [Resource]
   let moves: [BattleMoves.Move]
   let context: BattleResources.Context
   let stats: [BattleStats.Stat]
   let stat_cap: Int

   private func storage(_ resource: Resource) -> Int { BattleResources.STORAGE_MAX[resource.scope_name]! }

   /// The highest value a role holds.
   private func role_top(_ name: String?) -> Int
   {
      return name.flatMap { context.layout.role_info($0) }.map { (1 << $0.width) - 1 } ?? 0
   }

   /// The highest value a pool can hold: its storage, its role and, for a battler, its stat.
   func pool_cap(_ resource: Resource) -> Int
   {
      let own = resource.is_move ? storage(resource)
                                 : min(stats[resource.stat].bounds?.hi ?? stat_cap, BattleChecks.U16_MAX)
      return resource.persist_name == nil ? own : min(own, role_top(resource.persist_name))
   }

   private func bases(_ resource: Resource, _ moves: [BattleMoves.Move]) -> ValueRange
   {
      let found = moves.map { $0.base[resource.slot] }
      return ValueRange(found.min() ?? 0, found.max() ?? 0)
   }

   /// The highest maximum of a move resource over some moves.
   private func highest_maximum(_ resource: Resource, _ moves: [BattleMoves.Move]) throws -> Int
   {
      guard let formula = resource.max.flatMap({ context.ruleset.named_formulas[$0] }) else
      {
         return bases(resource, moves).hi
      }

      let ranges = [formula.inputs[0]: bases(resource, moves),
                    formula.inputs[1]: ValueRange(0, role_top(resource.raises_name))]

      return try BattleProgression.refusing_ruleset_errors {
         min(try FormulaBounds(where_: "\(resource.name) max", ranges: ranges,
                               constants: context.ruleset.constant_values).range(of: formula.tree).hi,
             formula.range.hi)
      }
   }

   /// Checks that every role a pool is kept in holds its highest value.
   func check_persist_roles(_ where_: String) throws
   {
      for (index, resource) in resources.enumerated()
      {
         guard let role = resource.persist_name else
         {
            continue
         }

         let need = min(resource.is_move ? try highest_maximum(resource, moves) : stats[resource.stat].bounds?.hi ?? 0,
                        storage(resource))
         let held = role_top(role)

         guard need > held else
         {
            continue
         }

         let source = resource.is_move ? (resource.max.map { "its max formula \(JsonText.repr($0))" }
                                          ?? "its largest base")
                                       : "its stat \(JsonText.repr(stats[resource.stat].name))"
         let width = context.layout.role_info(role)!.width
         throw ManifestError("\(where_): resources[\(index)] (\(resource.name)).persist: the role " +
                             "\(JsonText.repr(role)) is \(width) bits wide (up to \(held)); \(source) reaches " +
                             "\(need), so the write-back would truncate it")
      }
   }

   /// The most a move's own pool holds, with the reason.
   private func move_pool_top(_ resource: Resource, _ move: BattleMoves.Move) throws -> (Int, String)
   {
      let cap = pool_cap(resource)
      let base = move.base[resource.slot]

      guard let formula = resource.max else
      {
         return (min(base, cap), "the move's base \(JsonText.repr(resource.base ?? "")) is \(base)")
      }

      return (min(try highest_maximum(resource, [move]), cap),
              "its max formula \(JsonText.repr(formula)) of the move's base \(base) and the raises")
   }

   /// Checks that every cost can be paid.
   func check_costs(fallback: Int, _ entries: [Json], _ where_: String) throws
   {
      if entries.indices.contains(fallback), let stated = entries[fallback].object?.child("cost"),
         stated.entries.contains(where: { $1 != 0 && $1 != 0.0 })
      {
         let name = entries[fallback].object!["name"].words
         throw ManifestError("\(where_): moves[\(fallback)] (\(name)) is rules.fallback_move, which pays nothing: " +
                             "give it no cost")
      }

      for (index, move) in moves.enumerated() where index != fallback
      {
         for cost in move.cost where cost.formula == nil
         {
            let resource = resources[cost.resource]
            let (top, why) = resource.is_move ? try move_pool_top(resource, move)
                                              : (pool_cap(resource),
                                                 "its stat \(JsonText.repr(stats[resource.stat].name))")

            guard cost.amount > top || (resource.is_faint && cost.amount >= top) else
            {
               continue
            }

            let rule = resource.is_faint ? "paying never faints the user, so the pool must hold more than the cost"
                                         : "the move is usable only while the pool holds at least the cost"
            throw ManifestError("\(where_): moves[\(index)].cost.\(resource.name): \(cost.amount) can never be paid: " +
                                "the \(resource.name) pool holds at most \(top) (\(why)), and \(rule)")
         }
      }
   }

   // -- formulas -----------------------------------------------------------------------------------------------------

   private func check(_ formula: RulesetFormula, inputs: [ValueRange], output: ValueRange, _ what: String) throws
   {
      let place = "\(context.ruleset_name): \(formula.name) (\(what))"

      for (input, need) in zip(formula.inputs, inputs)
      {
         let have = formula.ranges[input]!

         guard have.holds(need) else
         {
            throw ManifestError("\(place): input \(JsonText.repr(input)) must cover \(need.words) (the engine passes " +
                                "values in that range); it declares \(have.words)")
         }
      }

      guard output.holds(formula.range) else
      {
         throw ManifestError("\(place): range must lie within \(output.words)")
      }
   }

   /// Checks that the formulas take what the engine passes, and give what it can keep.
   func check_formulas() throws
   {
      let formulas = context.ruleset.named_formulas

      for resource in resources
      {
         let pool = ValueRange(0, pool_cap(resource))

         if let formula = resource.max.flatMap({ formulas[$0] })
         {
            try check(formula, inputs: [bases(resource, moves), ValueRange(0, role_top(resource.raises_name))],
                      output: ValueRange(0, storage(resource)), "\(resource.name) max")
         }

         if let formula = resource.regen_formula.flatMap({ formulas[$0] })
         {
            try check(formula, inputs: [pool, pool], output: ValueRange(-storage(resource), storage(resource)),
                      "\(resource.name) regen")
         }
      }

      for cost in moves.flatMap(\.cost)
      {
         let resource = resources[cost.resource]
         let pool = ValueRange(0, pool_cap(resource))

         if let formula = cost.formula.flatMap({ formulas[$0] })
         {
            try check(formula, inputs: [pool, pool], output: ValueRange(0, storage(resource)),
                      "a \(resource.name) cost")
         }
      }
   }

   /// The formulas in the order of their numbers.
   func formula_ids() throws -> [String]
   {
      let used = resources.flatMap { [$0.max, $0.regen_formula] } + moves.flatMap(\.cost).map(\.formula)
      let names = used.compactMap { $0 }.distinct()
      let most = BattleChecks.NONE8

      guard names.count <= most else
      {
         throw ManifestError("\(names.count) distinct resource formulas; the engine numbers at most \(most) (\(most) " +
                             "is \"no formula\")")
      }

      return names
   }
}
