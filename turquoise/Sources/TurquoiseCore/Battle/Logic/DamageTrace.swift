/// One hit's damage, step by step, as the engine computes it.
public struct DamageTrace
{
   private static let DAMAGE = "damage"
   public static let DEFAULT_LEVEL = 50
   public static let WHOLE_POOL = 100
   private static let MAX_POSITIONS = BattleTurn.MAX_POSITIONS

   /// A creature of the calculator.
   public struct Fighter
   {
      public var species: String
      public var level = DEFAULT_LEVEL
      public var trait: String?
      public var passive: String?
      public var status: String?
      public var item: String?

      /// Every stat's genes and training.
      public var genes = 0
      public var training = 0

      /// How much of its hit points is left, in percent.
      public var hp_pct = WHOLE_POOL

      /// The stage of the stat the hit uses.
      public var stage = 0
      public var volatiles: [String] = []
      public var side_conditions: [String] = []

      /// How many creatures fight on its side; nil is one.
      public var active: Int?

      public init(_ species: String, level: Int = DEFAULT_LEVEL)
      {
         self.species = species
         self.level = level
      }
   }

   public let damage: Int

   /// The kind of the type tier that settled the hit ("zero", "ko"), or nil.
   public let decisive: String?

   /// What the pipeline was given; empty steps when no pipeline ran.
   public let inputs: OrderedMap<String, Int>
   public let trace: [PipelineTrace.Step]
   public let attacker: BattlerView
   public let defender: BattlerView

   /// The type the hit has, and the move's own.
   public let hit_type: String
   public let own_type: String

   // -- the battlers -------------------------------------------------------------------------------------------------

   private static func number(_ battle: CompiledBattle, _ list: String, _ name: String?, _ what: String) throws -> Int?
   {
      return try name.map { name in
         guard let number = battle.names[list].firstIndex(of: name) else
         {
            throw DocumentError("no \(what) \(JsonText.repr(name))")
         }

         return number
      }
   }

   /// The passive a species' first slot gives; an empty one takes the first filled slot the game draws from.
   static func first_passive(_ battle: CompiledBattle, _ species: BattleSpecies.Species) -> Int
   {
      let none = BattleChecks.NONE8
      let own = species.passives.first ?? none

      guard own == none else
      {
         return own
      }

      return zip(battle.passive_slots, species.passives).first { $0.rolled && $1 != none }?.1 ?? none
   }

   /// A creature as the point handlers read it, with every stage at 0.
   public static func view(_ battle: CompiledBattle, _ fighter: Fighter) throws -> BattlerView
   {
      guard let species = battle.species.first(where: { $0.name == fighter.species }) else
      {
         throw DocumentError("no species \(JsonText.repr(fighter.species))")
      }

      _ = try number(battle, "traits", fighter.trait, "trait")
      let count = battle.stats.count
      let genes = Array(repeating: fighter.genes, count: count)
      let stats = try battle.stats(of: fighter.species, level: fighter.level, genes: genes,
                                   training: Array(repeating: fighter.training, count: count), trait: fighter.trait)
      let pool = battle.stats.firstIndex(where: \.pool).map { stats[$0] } ?? 0
      let status = try number(battle, "statuses", fighter.status, "status")
      let item = try number(battle, "items", fighter.item, "item")
      let passive = try number(battle, "passives", fighter.passive, "passive")

      return BattlerView(stats: stats, max_hp: pool,
                         hp: BattleChecks.floor_divide(pool * fighter.hp_pct, WHOLE_POOL), level: fighter.level,
                         stages: Array(repeating: 0, count: battle.stages.count),
                         types: species.types.filter { $0 != BattleChecks.NONE8 },
                         passive: passive ?? first_passive(battle, species),
                         status: status.map { $0 + PointRunner.FIRST_LISTED } ?? 0,
                         item: item.map { $0 + PointRunner.FIRST_LISTED } ?? 0, genes: genes)
   }

   private static func add_conditions(_ battle: CompiledBattle, _ fighter: Fighter, to view: inout BattlerView) throws
   {
      for name in fighter.volatiles
      {
         view.volatiles |= 1 << (try number(battle, "volatiles", name, "volatile") ?? 0)
      }

      for name in fighter.side_conditions
      {
         view.side_conditions |= 1 << (try number(battle, "side_conditions", name, "side condition") ?? 0)
      }

      if let active = fighter.active
      {
         guard (1...MAX_POSITIONS).contains(active) else
         {
            throw DocumentError("battlers on a side: 1 to \(MAX_POSITIONS), got \(active)")
         }

         view.side_active = active
      }
   }

   // -- the hit ------------------------------------------------------------------------------------------------------

   private static func stage_range(_ battle: CompiledBattle, _ stat: Int) -> ValueRange
   {
      let stage = battle.stats[stat].stage
      return stage == BattleChecks.NONE8 ? ValueRange(0, 0) : battle.stages[stage].range
   }

   /// The stages a damaging move's two stats take, or nil for another move.
   public static func stage_ranges(_ project: BattleProject,
                                   _ move: String) -> (offense: ValueRange, defense: ValueRange)?
   {
      guard let battle = try? project.compiled(), let number = battle.names["moves"].firstIndex(of: move) else
      {
         return nil
      }

      let category = battle.categories[battle.moves[number].category]
      return category.offense == BattleChecks.NONE8 ? nil
             : (stage_range(battle, category.offense), stage_range(battle, category.defense))
   }

   /// One hit's damage: the type tiers that settle it, else the damage pipeline with every point handler.
   /// - Parameters:
   ///   - roll: The number the pipeline draws.
   ///   - spread: Whether the move hits several targets.
   public static func hit(_ project: BattleProject, _ attacker: Fighter, _ defender: Fighter, _ move: String,
                          roll: Int = 0, crit: Bool = false, weather: String? = nil,
                          spread: Bool = false) throws -> DamageTrace
   {
      let battle = try project.compiled()
      try project.check_level(attacker.level)

      if defender.level != attacker.level
      {
         try project.check_level(defender.level, "defender level")
      }

      try RecordEdits.check_stat_inputs(project, [("gene", [attacker.genes]), ("training", [attacker.training])])

      guard let number = try number(battle, "moves", move, "move") else
      {
         throw DocumentError("no move \(JsonText.repr(move))")
      }

      let weather = try self.number(battle, "weathers", weather, "weather") ?? BattleChecks.NONE8
      var user = try view(battle, attacker)
      var target = try view(battle, defender)
      try add_conditions(battle, attacker, to: &user)
      try add_conditions(battle, defender, to: &target)

      let hit = battle.moves[number]
      let category = battle.categories[hit.category]

      guard category.offense != BattleChecks.NONE8 else
      {
         throw DocumentError("\(move)'s category \(battle.names["categories"][hit.category]) is not damaging")
      }

      let offense = battle.stats[category.offense].stage
      let defense = battle.stats[category.defense].stage

      if offense != BattleChecks.NONE8
      {
         user.stages[offense] = battle.stages[offense].range.clamp(attacker.stage)
      }

      if defense != BattleChecks.NONE8
      {
         target.stages[defense] = battle.stages[defense].range.clamp(defender.stage)
      }

      // The hit's type is settled first, before any critical hit; the rest of the hit reads it.
      var runner = PointRunner(battle: battle, user: user, target: target, move: number, weather: weather)
      let type = runner.hit_type()
      let effect = battle.chart.effect(of: type, on: target.types)
      let stage = { (view: BattlerView, place: Int) in view.stages.indices.contains(place) ? view.stages[place] : 0 }
      let inputs = OrderedMap<String, Int>([
         ("level", user.level), ("move_power", hit.power), ("offense_raw", user.stats[category.offense]),
         ("offense_stage", stage(user, offense)), ("defense_raw", target.stats[category.defense]),
         ("defense_stage", stage(target, defense)), ("crit", crit ? 1 : 0), ("spread", spread ? 1 : 0),
         ("same_type", user.types.contains(type) ? 1 : 0), ("type_exp", effect.exp), ("offense_stage_id", offense),
         ("defense_stage_id", defense)])
      let types = battle.names["types"]

      let trace = { (damage: Int, steps: [PipelineTrace.Step]) in
         DamageTrace(damage: damage, decisive: effect.decisive, inputs: inputs, trace: steps, attacker: user,
                     defender: target, hit_type: types[type], own_type: types[hit.type])
      }

      if let decisive = effect.decisive
      {
         return trace(decisive == TypeChart.DECISIVE[0] ? 0 : target.hp, [])
      }

      runner.crit = crit ? 1 : 0
      runner.move_type = type
      var seen: [Int] = []

      let run = try battle.pipelines.run(DAMAGE, Dictionary(uniqueKeysWithValues: Array(inputs.entries)),
                                         types: effect.factors, roll: BoundRuleset.fixed_roll(roll))
      {
         seen.append($1)
         return runner.run($0, $1)
      }

      return trace(run.outputs[DAMAGE] ?? 0,
                   PipelineTrace.steps(battle.pipelines.pipelines[DAMAGE], run, before: seen))
   }
}
