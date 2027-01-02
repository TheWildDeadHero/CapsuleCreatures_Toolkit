/// The damage calculator: two creatures, a move and what is around them, with every step of the hit. Changes that are
/// not saved yet count.
final class DamageCalculator
{
   /// The keys of its controls.
   enum Key
   {
      static let TRACE = "trace"
      static let DAMAGE = "damage"
      static let ATTACKER = "Attacker"
      static let DEFENDER = "Defender"
      static let DEFENDER_LEVEL = "Defender level (0: the same)"
      static let ROLL = "Roll"
      static let CRITICAL = "Critical hit"
      static let SPREAD = "Spread"
      static let HP = "HP %"
      static let OFFENSE_STAGE = "Offense stage"
      static let DEFENSE_STAGE = "Defense stage"
      static let ATTACKER_VOLATILE = "Attacker volatile"
      static let DEFENDER_VOLATILE = "Defender volatile"
      static let ATTACKER_SIDE = "Attacker side"
      static let DEFENDER_SIDE = "Defender side"
      static let ACTIVE = "Defender side battlers"
   }

   /// The names to choose from, as the battle last compiled.
   private struct Names
   {
      var lists: [String: [String]] = [:]

      /// The moves that do damage.
      var moves: [String] = []

      subscript(list: String) -> [String] { lists[list] ?? [] }
   }

   private static let NONE = "(none)"
   private static let SPECIES_PASSIVE = "(species' first)"
   private static let LISTS = ["species", "weathers", "statuses", "items", "traits", "passives", "volatiles",
                               "side_conditions"]

   /// The highest roll offered; the engine keeps it below each roll's span.
   private static let HIGHEST_ROLL = 255
   private static let GENES = "gene"
   private static let TRAINING = "training"
   private static let COLUMNS = [DataTable.Column("Step", width: 50), DataTable.Column("Variable", width: 120),
                                 DataTable.Column("Before", width: 80), DataTable.Column("Value", width: 80),
                                 DataTable.Column("What it does")]

   var on_change: () -> Void = {}

   /// The game's word for a concept.
   var word: (String) -> String = { $0 }

   private let project: BattleProject
   private var names = Names()
   private var attacker = DamageTrace.Fighter("")
   private var defender = DamageTrace.Fighter("")

   /// The defender's level; 0 is the attacker's.
   private var defender_level = 0
   private var move = ""
   private var roll = 0
   private var is_critical = false
   private var is_spread = false
   private var weather: String?

   init(_ project: BattleProject)
   {
      self.project = project
      defender.active = 1
   }

   // -- what can be chosen -------------------------------------------------------------------------------------------

   /// Reads the names when the battle compiles, and keeps the choices that are still there.
   private func read_names()
   {
      guard let battle = try? project.compiled() else
      {
         return
      }

      names.lists = Dictionary(uniqueKeysWithValues: DamageCalculator.LISTS.map { ($0, battle.names[$0]) })
      names.moves = zip(battle.names["moves"], battle.moves).filter {
         battle.categories[$1.category].offense != BattleChecks.NONE8
      }.map(\.0)

      let species = names["species"]
      let kept = { (name: String?, list: String) in name.flatMap { self.names[list].contains($0) ? $0 : nil } }
      attacker.species = kept(attacker.species, "species") ?? species.first ?? ""
      defender.species = kept(defender.species, "species") ?? species.dropFirst().first ?? species.first ?? ""
      move = names.moves.contains(move) ? move : names.moves.first ?? ""
      weather = kept(weather, "weathers")
      attacker.status = kept(attacker.status, "statuses")
      attacker.item = kept(attacker.item, "items")
      attacker.passive = kept(attacker.passive, "passives")
      attacker.trait = kept(attacker.trait, "traits")
      defender.trait = kept(defender.trait, "traits")
      attacker.volatiles = attacker.volatiles.filter(names["volatiles"].contains)
      defender.volatiles = defender.volatiles.filter(names["volatiles"].contains)
      attacker.side_conditions = attacker.side_conditions.filter(names["side_conditions"].contains)
      defender.side_conditions = defender.side_conditions.filter(names["side_conditions"].contains)
   }

   /// Keeps the numbers inside what the battle allows now.
   private func fit(_ inputs: OrderedMap<String, Int>, _ stages: (offense: ValueRange, defense: ValueRange)?)
   {
      let highest = max(1, project.level_max)
      attacker.level = min(attacker.level, highest)
      defender_level = min(defender_level, highest)
      let genes = min(attacker.genes, inputs[DamageCalculator.GENES] ?? 0)
      let training = min(attacker.training, inputs[DamageCalculator.TRAINING] ?? 0)
      (attacker.genes, defender.genes) = (genes, genes)
      (attacker.training, defender.training) = (training, training)
      attacker.stage = stages?.offense.clamp(attacker.stage) ?? attacker.stage
      defender.stage = stages?.defense.clamp(defender.stage) ?? defender.stage
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private func choice(_ label: String, _ names: [String], _ picked: String, _ set: @escaping (String) -> Void) -> Node
   {
      return .choice(label, names, picked) { [weak self] in
         set($0)
         self?.on_change()
      }
   }

   /// A choice that may be none.
   private func choice(_ label: String, _ list: String, none: String = NONE, _ picked: String?,
                       _ set: @escaping (String?) -> Void) -> Node
   {
      return choice(label, [none] + names[list], picked ?? none) { set($0 == none ? nil : $0) }
   }

   private func number(_ label: String, _ value: Int, _ range: ClosedRange<Int>, _ set: @escaping (Int) -> Void) -> Node
   {
      return .number(label, value, range) { [weak self] in
         set($0)
         self?.on_change()
      }
   }

   private func check(_ label: String, _ value: Bool, _ set: @escaping (Bool) -> Void) -> Node
   {
      return .check(label, value) { [weak self] in
         set($0)
         self?.on_change()
      }
   }

   func view() -> Node
   {
      read_names()
      let inputs = RecordEdits.stat_inputs(project)
      let stages = DamageTrace.stage_ranges(project, move)
      fit(inputs, stages)

      return .column(.scroll(form(inputs, stages)).with(fills: true), result.with(fills: true))
   }

   private func form(_ inputs: OrderedMap<String, Int>, _ stages: (offense: ValueRange, defense: ValueRange)?) -> Node
   {
      let highest = max(1, project.level_max)
      let any_stage = -RulesetLanguage.STAGE_LIMIT...RulesetLanguage.STAGE_LIMIT
      let offense = stages.map { $0.offense.lo...$0.offense.hi } ?? any_stage
      let defense = stages.map { $0.defense.lo...$0.defense.hi } ?? any_stage

      return .column(
         .row(choice(Key.ATTACKER, names["species"], attacker.species) { [weak self] in self?.attacker.species = $0 },
              choice(Key.DEFENDER, names["species"], defender.species) { [weak self] in self?.defender.species = $0 },
              choice(word("move"), names.moves, move) { [weak self] in self?.move = $0 }),
         .row(number(word("level"), attacker.level, 1...highest) { [weak self] in self?.attacker.level = $0 },
              number(Key.DEFENDER_LEVEL, defender_level, 0...highest) { [weak self] in self?.defender_level = $0 },
              number(Key.ROLL, roll, 0...DamageCalculator.HIGHEST_ROLL) { [weak self] in self?.roll = $0 }),
         .row(choice(word("weather"), "weathers", weather) { [weak self] in self?.weather = $0 },
              choice(word("status"), "statuses", attacker.status) { [weak self] in self?.attacker.status = $0 },
              choice(word("item"), "items", attacker.item) { [weak self] in self?.attacker.item = $0 }),
         .row(choice(word("passive"), "passives", none: DamageCalculator.SPECIES_PASSIVE, attacker.passive)
              { [weak self] in
                 self?.attacker.passive = $0
              },
              choice(word("trait"), "traits", attacker.trait) { [weak self] in self?.attacker.trait = $0 },
              choice("Defender \(word("trait"))", "traits", defender.trait)
              { [weak self] in
                 self?.defender.trait = $0
              }),
         .row(stat_input(DamageCalculator.GENES, "genes", attacker.genes, inputs)
              { [weak self] in
                 self?.attacker.genes = $0
              },
              stat_input(DamageCalculator.TRAINING, "training", attacker.training, inputs)
              { [weak self] in
                 self?.attacker.training = $0
              },
              number(Key.HP, attacker.hp_pct, 1...DamageTrace.WHOLE_POOL)
              { [weak self] in
                 self?.attacker.hp_pct = $0
              }),
         .row(number(Key.OFFENSE_STAGE, attacker.stage, offense) { [weak self] in self?.attacker.stage = $0 },
              number(Key.DEFENSE_STAGE, defender.stage, defense) { [weak self] in self?.defender.stage = $0 },
              number(Key.ACTIVE, defender.active ?? 1, 1...BattleTurn.MAX_POSITIONS) { [weak self] in
                 self?.defender.active = $0
              }),
         .row(choice(Key.ATTACKER_VOLATILE, "volatiles", attacker.volatiles.first) { [weak self] in
                 self?.attacker.volatiles = [$0].compactMap { $0 }
              },
              choice(Key.DEFENDER_VOLATILE, "volatiles", defender.volatiles.first) { [weak self] in
                 self?.defender.volatiles = [$0].compactMap { $0 }
              }),
         .row(choice(Key.ATTACKER_SIDE, "side_conditions", attacker.side_conditions.first) { [weak self] in
                 self?.attacker.side_conditions = [$0].compactMap { $0 }
              },
              choice(Key.DEFENDER_SIDE, "side_conditions", defender.side_conditions.first) { [weak self] in
                 self?.defender.side_conditions = [$0].compactMap { $0 }
              }),
         .row(check(Key.CRITICAL, is_critical) { [weak self] in self?.is_critical = $0 },
              check(Key.SPREAD, is_spread) { [weak self] in self?.is_spread = $0 }))
   }

   /// A number for every stat of both creatures; nil when the record holds none: the formulas then read 0.
   private func stat_input(_ input: String, _ concept: String, _ value: Int, _ inputs: OrderedMap<String, Int>,
                           _ set: @escaping (Int) -> Void) -> Node?
   {
      return inputs[input].map { number(word(concept), value, 0...$0, set) }
   }

   // -- the hit ------------------------------------------------------------------------------------------------------

   private func hit() throws -> DamageTrace
   {
      var target = defender
      target.level = defender_level == 0 ? attacker.level : defender_level
      return try DamageTrace.hit(project, attacker, target, move, roll: roll, crit: is_critical, weather: weather,
                                 spread: is_spread)
   }

   private var result: Node
   {
      guard !attacker.species.isEmpty, !move.isEmpty else
      {
         return .column(.label("The calculator needs a species and a move that does damage.", .muted))
      }

      do
      {
         let hit = try hit()
         let tier = hit.decisive.map { " (decisive type tier \($0): no pipeline runs)" } ?? ""
         let type = hit.hit_type == hit.own_type ? "" : "; hits as \(hit.hit_type) (move_type point; its own type: " +
                                                        "\(hit.own_type))"
         let inputs = hit.inputs.entries.map { "\($0) \($1)" }.joined(separator: ", ")
         let rows = hit.trace.map { step in
            [String(step.index), step.variable, step.before.map(String.init) ?? "", String(step.value), step.text]
               .map { DataTable.Cell($0) }
         }
         return .column(.label("Damage \(hit.damage)\(tier)\(type)", .heading).with(key: Key.DAMAGE),
                        .label("Inputs: \(inputs)", .muted),
                        Node(.table(DataTable(DamageCalculator.COLUMNS, rows))).with(key: Key.TRACE, fills: true))
      }
      catch
      {
         return .column(.label("No result: \(words(for: error))", .error).with(key: Key.DAMAGE))
      }
   }
}
