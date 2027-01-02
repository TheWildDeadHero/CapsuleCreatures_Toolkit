/// A creature as point handlers read it.
public struct BattlerView
{
   public var stats: [Int]
   public var max_hp: Int
   public var hp: Int
   public var level: Int
   public var stages: [Int]

   /// Its types' numbers.
   public var types: [Int]

   /// The number of its passive, or `BattleChecks.NONE8`.
   public var passive: Int

   /// The numbers of its status and item; 0 is none.
   public var status: Int
   public var item: Int
   public var genes: [Int]

   /// A bit per volatile on it and per condition on its side.
   public var volatiles = 0
   public var side_conditions = 0

   /// How many creatures fight on its side.
   public var side_active = 1
}

/// Runs the handlers of the ruleset's points for one hit, as the engine does (the engine's tools/battlec/pipelines.py,
/// `point_runner`).
public struct PointRunner
{
   private static let SIDE_SUBJECT = 0x80

   /// The number of the first status and item.
   public static let FIRST_LISTED = 1

   private static let NONE8 = BattleChecks.NONE8
   private static let NONE16 = BattleChecks.NONE16

   let battle: CompiledBattle
   let user: BattlerView?
   let target: BattlerView?

   /// The move's number.
   var move: Int?
   var weather = BattleChecks.NONE8
   var crit = 0
   var turn = 1

   /// The hit's type when it is not the move's own.
   var move_type: Int?

   private var hit: BattleMoves.Move? { move.map { battle.moves[$0] } }
   private var type: Int { move_type ?? hit?.type ?? PointRunner.NONE8 }

   private var category: Int
   {
      guard let move, let hit else
      {
         return PointRunner.NONE8
      }

      return move_type.map { battle.category(of: move, hitting_as: $0) } ?? hit.category
   }

   // -- what handlers ask --------------------------------------------------------------------------------------------

   private func battler(_ subject: Int, _ holder: BattlerView?, _ other: BattlerView?) -> BattlerView?
   {
      let battlers = [holder, other, user, target]
      return battlers.indices.contains(subject) ? battlers[subject] : nil
   }

   private static func has_bit(_ bits: Int, _ place: Int) -> Bool { bits >> place & 1 == 1 }

   private func has(_ kind: String, _ subject: Int, _ id: Int, _ holder: BattlerView?, _ other: BattlerView?) -> Bool
   {
      if kind == "move_flag"
      {
         return hit.map { PointRunner.has_bit($0.flags, id) } ?? false
      }

      // A side condition takes a battler or its side.
      let who = kind == "side_cond" ? subject & ~PointRunner.SIDE_SUBJECT : subject

      guard let battler = battler(who, holder, other) else
      {
         return false
      }

      switch kind
      {
         case "status":
            return battler.status == id + PointRunner.FIRST_LISTED

         case "volatile":
            return PointRunner.has_bit(battler.volatiles, id)

         case "type":
            return battler.types.contains(id)

         case "side_cond":
            return PointRunner.has_bit(battler.side_conditions, id)

         default:
            return false
      }
   }

   private func move_field(_ ref: String, _ argument: Int) -> Int?
   {
      switch ref
      {
         case "move_base":
            let resource = battle.resources.indices.contains(argument) ? battle.resources[argument] : nil
            return resource?.is_move == true ? hit?.base[resource!.slot] ?? 0 : 0

         case "move_cost":
            return hit?.cost.first { $0.resource == argument }?.amount ?? 0

         case "move_type":
            return type

         case "move_category":
            return category

         case "move_power":
            return hit?.power ?? 0

         case "move_accuracy":
            return hit?.accuracy ?? 0

         case "move_priority":
            return hit?.priority ?? 0

         case "weather_id":
            return weather

         case "weather_turns":
            return 0

         case "turn":
            return turn

         case "crit":
            return crit

         case "move":
            return move ?? PointRunner.NONE16

         default:
            return nil
      }
   }

   private func field(_ ref: String, _ subject: Int, _ argument: Int, _ holder: BattlerView?,
                      _ other: BattlerView?) -> Int
   {
      if let found = move_field(ref, argument)
      {
         return found
      }

      let who = ref == "side_active" ? subject & ~PointRunner.SIDE_SUBJECT : subject
      let battler = battler(who, holder, other)
      let element = { (list: [Int]?, missing: Int) in
         list?.indices.contains(argument) == true ? list![argument] : missing
      }

      switch ref
      {
         case "battler", "passive":
            return ref == "passive" ? battler?.passive ?? PointRunner.NONE8 : PointRunner.NONE8

         case "status":
            return battler.map(\.status).flatMap { $0 != 0 ? $0 - PointRunner.FIRST_LISTED : nil } ?? PointRunner.NONE8

         case "item":
            return battler.map(\.item).flatMap { $0 != 0 ? $0 - PointRunner.FIRST_LISTED : nil } ?? PointRunner.NONE16

         case "species", "last_move":
            return battler == nil ? PointRunner.NONE16 : 0

         case "stat":
            return element(battler?.stats, 0)

         case "stage":
            return element(battler?.stages, 0)

         case "gene":
            return element(battler?.genes, 0)

         case "type":
            return element(battler?.types, PointRunner.NONE8)

         case "alive":
            return battler.map { $0.hp > 0 ? 1 : 0 } ?? 0

         case "hp":
            return battler?.hp ?? 0

         case "max_hp":
            return battler?.max_hp ?? 0

         case "level":
            return battler?.level ?? 0

         case "side_active":
            return battler?.side_active ?? 0

         default:
            return 0
      }
   }

   // -- running ------------------------------------------------------------------------------------------------------

   private func handlers(_ list: String, _ names: [String]) -> [PointHandlers.Handler]
   {
      let kind = PointHandlers.OWNER_KINDS[list]!
      return names.compactMap { battle.spans[OwnerKey(kind, $0)] }.flatMap { battle.handlers.table[$0.range] }
   }

   private func names(_ list: String, _ places: [Int]) -> [String]
   {
      let names = battle.names[list]
      return places.filter(names.indices.contains).map { names[$0] }
   }

   private func handlers(of battler: BattlerView, _ kind: String) -> [PointHandlers.Handler]
   {
      let first = PointRunner.FIRST_LISTED
      let set = { (list: String, bits: Int) in
         battle.names[list].enumerated().filter { PointRunner.has_bit(bits, $0.offset) }.map(\.element)
      }

      switch kind
      {
         case "passive":
            return handlers("passives", names("passives", [battler.passive]))

         case "item":
            return handlers("items", names("items", [battler.item - first]))

         case "status":
            return handlers("statuses", names("statuses", [battler.status - first]))

         case "volatile":
            return handlers("volatiles", set("volatiles", battler.volatiles))

         default:
            return handlers("side_conditions", set("side_conditions", battler.side_conditions))
      }
   }

   /// The value after a point's handlers, or nil when none runs. Every handler sees the value inside the points' range.
   public func run(_ name: String, _ given: Int) -> Int?
   {
      guard let point = battle.pipelines.points[name]?.point else
      {
         return nil
      }

      var calls: [(PurePointCode, BattlerView?, BattlerView?)] = []

      for source in point.sources
      {
         let parts = source.split(separator: ".").map(String.init)
         let from_target = parts.count > 1 && parts[0] == "target"
         let (holder, other) = from_target ? (target, user) : (user, target)
         let found: [PointHandlers.Handler]

         if source == "weather"
         {
            found = handlers("weathers", names("weathers", [weather]))
         }
         else if holder == nil
         {
            continue
         }
         else if source == "move"
         {
            found = handlers("moves", names("moves", [move ?? PointRunner.NONE16]))
         }
         else
         {
            found = handlers(of: holder!, parts.last ?? "")
         }

         calls += found.filter { $0.hook == PointHandlers.POINT_BASE + point.id }
            .map { (battle.handlers.entries[$0.first].code, holder, other) }
      }

      guard !calls.isEmpty else
      {
         return nil
      }

      return calls.reduce(given) { value, call in
         let (code, holder, other) = call

         return code.run(RulesetLanguage.POINT_VALUE_RANGE.clamp(value)) { question in
            switch question
            {
               case .field(let ref, let subject, let argument):
                  return field(ref, subject, argument, holder, other)

               case .has(let kind, let subject, let id):
                  return has(kind, subject, id, holder, other) ? 1 : 0
            }
         }
      }
   }

   /// The type the move hits with: its own, or what the ruleset's `move_type` point makes of it.
   func hit_type() -> Int
   {
      let own = hit?.type ?? PointRunner.NONE8
      let changed = run(RulesetLanguage.MOVE_TYPE_POINT, own)
      return changed.flatMap { battle.types.indices.contains($0) ? $0 : nil } ?? own
   }
}

extension CompiledBattle
{
   /// Whether any owner has a handler for a point.
   public func handles(_ point: String) -> Bool
   {
      let id = pipelines.points[point]?.point.id
      return id != nil && handlers.table.contains { $0.hook == PointHandlers.POINT_BASE + id! }
   }

   /// The category a move hits with when it hits as another type.
   public func category(of move: Int, hitting_as type: Int) -> Int
   {
      let own = moves[move]

      guard let hit_categories, type != own.type, hit_categories.indices.contains(type),
            categories[own.category].offense != BattleChecks.NONE8 else
      {
         return own.category
      }

      return hit_categories[type]
   }

   /// A creature's stats as the engine computes them.
   /// - Parameters:
   ///   - genes: One value for each stat, like `training` and `awaken`; empty is all 0.
   ///   - trait: The trait's name.
   public func stats(of species: String, level: Int, genes: [Int] = [], training: [Int] = [], awaken: [Int] = [],
                     trait: String? = nil) throws -> [Int]
   {
      guard let found = self.species.first(where: { $0.name == species }) else
      {
         throw DocumentError("no species \(JsonText.repr(species))")
      }

      let percents = trait.flatMap { names["traits"].firstIndex(of: $0) }.map { traits[$0].pct }
      let input = { (list: [Int], place: Int) in list.isEmpty ? 0 : list[place] }

      return try stats.enumerated().map { place, stat in
         try ruleset.stat_formulas[stat.formula]!.run([
            "base": found.base[place], "gene": input(genes, place), "training": input(training, place),
            "awaken": input(awaken, place), "level": level, "trait_pct": percents?[place] ?? BattleChecks.PERCENT])
      }
   }
}
