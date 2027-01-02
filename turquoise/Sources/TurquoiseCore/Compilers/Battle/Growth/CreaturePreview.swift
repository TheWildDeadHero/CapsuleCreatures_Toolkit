/// What the engine's rules make of one creature, for the editor's previews (the previews of the engine's
/// tools/battlec/growth.py, progression.py and field.py).
///
/// A record holds values by role: whole numbers, `{stat: value}` for the roles of stats, or lists. The species is named
/// by "species", or by its key in "species_key"; roles left out read 0.
public struct CreaturePreview
{
   private static let SPECIES_KEY = "species"
   private static let KEY_ROLE = "species_key"
   private static let MOVES_KEY = "moves"
   private static let PASSIVE_ROLE = "passive_selector"

   public let battle: CompiledBattle
   public let record: JsonObject

   public init(_ battle: CompiledBattle, _ record: JsonObject)
   {
      self.battle = battle
      self.record = record
   }

   // -- the creature -------------------------------------------------------------------------------------------------

   /// The place of its species.
   func species_place() throws -> Int
   {
      let name = record[CreaturePreview.SPECIES_KEY]
      let place = record.has(CreaturePreview.SPECIES_KEY)
         ? battle.species.firstIndex { $0.name == name.text }
         : battle.species.firstIndex { $0.key == record[CreaturePreview.KEY_ROLE].whole ?? 0 }

      guard let place else
      {
         throw DocumentError("no species \(JsonText.repr(name.is_null ? record[CreaturePreview.KEY_ROLE] : name))")
      }

      return place
   }

   /// What a derived role's expression reads: the stored roles, and the fields of its species.
   func inputs() -> [String: Int]
   {
      let roles = BattleProgression.derived_inputs(battle.layout).map { input in
         (input.name, (record[input.role].whole ?? 0) >> input.shift & input.mask)
      }
      let species = battle.species.last { $0.key == record[CreaturePreview.KEY_ROLE].whole ?? 0 }
      let fields = battle.species_fields.map { field in
         (BattleProgression.SPECIES_PREFIX + field.name, species?.fields[field.name] ?? field.default)
      }

      return Dictionary(roles + fields) { $1 }
   }

   /// The value of every derived role.
   public func derived_values() throws -> OrderedMap<String, Json>
   {
      let values = inputs()
      return OrderedMap(try battle.generation.compactMap { entry in
         guard let formula = entry.formula, entry.kind_name == BattleProgression.DERIVED_KIND else
         {
            return nil
         }

         return (entry.role, shaped(entry, try (0..<max(entry.count, 1)).map { try formula.run(values, element: $0) }))
      })
   }

   /// A role's values as a record holds them.
   private func shaped(_ entry: BattleProgression.GenerationEntry, _ values: [Int]) -> Json
   {
      if entry.count == 1
      {
         return .int(values[0])
      }

      return RecordRoleTable.PER_STAT_ROLES.contains(entry.role)
         ? .object(JsonObject(zip(battle.stats, values).map { ($0.name, .int($1)) })) : .integers(values)
   }

   /// The record with its stored derived roles following the others again, but for some that stay.
   public func rederived(keeping kept: Set<String> = []) throws -> JsonObject
   {
      let made = record.copy()

      for entry in battle.generation where entry.kind_name == BattleProgression.DERIVED_KIND &&
                                           !kept.contains(entry.role) && battle.layout.role_info(entry.role) != nil
      {
         let values = CreaturePreview(battle, made).inputs()
         made[entry.role] = try entry.formula.map { formula in
            shaped(entry, try (0..<entry.count).map { try formula.run(values, element: $0) })
         } ?? .null
      }

      return made
   }

   /// Its form's number; 0 for the species' own.
   func form() throws -> Int
   {
      guard let role = battle.transform.transformation.form_role_name else
      {
         return 0
      }

      return record.has(role) ? record[role].whole ?? 0 : try derived_values()[role]?.whole ?? 0
   }

   /// The base stats and passives its form gives.
   private func shape() throws -> (base: [Int], passives: [Int])
   {
      let (place, form) = (try species_place(), try form())
      let forms = battle.transform.species[place].forms

      if forms.indices.contains(form - 1)
      {
         return (forms[form - 1].base, forms[form - 1].passives)
      }

      return (battle.species[place].base, battle.species[place].passives)
   }

   /// Its stats.
   public func stats() throws -> [Int]
   {
      let base = try shape().base
      let per_stat = { (role: String) in battle.stats.map { record[role].object?[$0.name].whole ?? 0 } }
      let (genes, training, awaken) = (per_stat("stat_genes"), per_stat("stat_training"), per_stat("stat_awaken"))
      let trait = record["trait"].whole ?? 0
      let percents = battle.traits.indices.contains(trait) ? battle.traits[trait].pct
                                                           : battle.stats.map { _ in BattleChecks.PERCENT }
      let level = max(1, min(record.get("level", missing: 1).whole ?? 0, battle.rules.level_max))

      return try battle.stats.enumerated().map { place, stat in
         let value = try battle.ruleset.stat_formulas[stat.formula]!.run([
            "base": base[place], "gene": genes[place], "training": training[place], "awaken": awaken[place],
            "level": level, "trait_pct": percents[place]])
         return max(1, min(BattleChecks.U16_MAX, value))
      }
   }

   // -- its changes --------------------------------------------------------------------------------------------------

   /// The value of everything a growth condition reads.
   /// - Parameters:
   ///   - item: the item it comes with, where the trigger has one.
   ///   - context: values of the structure's own context, as numbers or names; the others are their defaults.
   public func condition_values(_ trigger: String, item: String? = nil,
                                context: [String: Json] = [:]) throws -> [String: Int]
   {
      let derived = try derived_values()
      var values: [String: Int] = [:]

      for (role, parts) in battle.transform.scope.roles.entries
      {
         let value = record.has(role) ? record[role] : derived[role] ?? 0
         parts.forEach { values[$0.input] = $0.part.value(of: value) }
      }

      for (stat, value) in zip(battle.stats, try stats())
      {
         values[WhenScope.STAT_PREFIX + stat.name] = value
      }

      let species = battle.species[try species_place()]
      battle.species_fields.forEach { values[BattleProgression.SPECIES_PREFIX + $0.name] = species.fields[$0.name] }
      values[WhenScope.TRIGGER_INPUT] = GrowthRules.TRIGGERS.firstIndex(of: trigger) ?? 0
      let takes_item = GrowthRules.ITEM_TRIGGERS.contains(trigger)
      values[WhenScope.ITEM_INPUT] = takes_item ? item.flatMap { battle.names["items"].firstIndex(of: $0) }
                                                      .map { $0 + 1 } ?? 0 : 0

      for own in battle.transform.transformation.contexts
      {
         let given = context[own.name]
         values[own.name] = given?.text.flatMap { own.values.firstIndex(of: $0) } ?? given?.whole ?? own.default
      }

      return values
   }

   private func holds(_ rule: Int, _ values: [String: Int]) throws -> Bool
   {
      return try battle.transform.rules[rule].holds(values)
   }

   /// What a trigger makes of a creature.
   public enum Change: Equatable
   {
      /// The game's own condition stops every change.
      case blocked
      case species(into: String, also: String?, takes_item: Bool)

      /// A form and its number; 0 is the species' own.
      case form(String, Int)
   }

   /// The change a trigger starts, or nil for none: the first of the species' changes, then of its forms, that can.
   public func change(_ trigger: String, item: String? = nil, context: [String: Json] = [:]) throws -> Change?
   {
      let values = try condition_values(trigger, item: item, context: context)
      let bit = 1 << (GrowthRules.TRIGGERS.firstIndex(of: trigger) ?? 0)

      if let blocked = battle.transform.blocked, try holds(blocked, values)
      {
         return .blocked
      }

      let growth = battle.transform.species[try species_place()]

      if let found = try growth.transforms.first(where: { try $0.triggers & bit != 0 && holds($0.rule, values) })
      {
         return .species(into: found.into_name, also: found.also_name, takes_item: found.takes_item)
      }

      let current = try form()

      for (index, form) in growth.forms.enumerated() where form.triggers & bit != 0 && index + 1 != current
      {
         if let rule = form.rule, try holds(rule, values)
         {
            return .form(form.name, index + 1)
         }
      }

      if current != 0, growth.base_triggers & bit != 0, let rule = growth.base_rule, try holds(rule, values)
      {
         return .form(GrowthSpecies.BASE_FORM, 0)
      }

      return nil
   }

   // -- the field ----------------------------------------------------------------------------------------------------

   /// Its passive as conditions read it: one more than its number, or 0 for none.
   func passive_value() throws -> Int
   {
      let passives = try shape().passives
      let slots = battle.passive_slots
      let mask = (1 << (Int.bitWidth - max(slots.count - 1, 0).leadingZeroBitCount)) - 1
      let place = (record[CreaturePreview.PASSIVE_ROLE].whole ?? 0) & mask
      let none = BattleChecks.NONE8
      var found = place < min(slots.count, passives.count) ? passives[place] : none

      if found == none
      {
         found = zip(passives, slots).first { $0 != none && $1.rolled }?.0 ?? none
      }

      return found == none ? 0 : found + 1
   }

   /// The value of everything a field action's condition reads.
   /// - Parameters:
   ///   - game: values of the game's flags and variables ("flag.NAME", "var.NAME"); the others are 0.
   ///   - context: values of the structure's own context, as numbers or names; the others are their defaults.
   public func field_values(game: [String: Int] = [:], context: [String: Json] = [:]) throws -> [String: Int]
   {
      var values = try condition_values(FieldRules.LEAD_TRIGGER, context: context)
      let known = record[CreaturePreview.MOVES_KEY].array?.items ?? []

      for (index, move) in battle.names["moves"].enumerated()
      {
         let knows = known.contains { $0.text == move || $0.whole == index }
         values[FieldActions.move_word(move)] = knows ? 1 : 0
      }

      values[FieldActions.PASSIVE_INPUT] = try passive_value()
      battle.field_actions.refs.forEach { values[$0.input] = game[$0.input] ?? 0 }
      return values
   }

   /// Whether a rule of who leads holds for it.
   func leads(by rule: Int) throws -> Bool { try holds(rule, condition_values(FieldRules.LEAD_TRIGGER)) }

   /// Whether it can do a field action.
   func can_do(_ action: FieldActions.Action, game: [String: Int] = [:]) throws -> Bool
   {
      return try holds(action.rule, field_values(game: game))
   }
}

/// What winning makes of a creature's training values.
extension CompiledBattle
{
   /// The training values after defeating one foe.
   /// - Parameters:
   ///   - training: its values before, one for each stat.
   ///   - level: its own level.
   public func training_gain(_ training: [Int], foe: String, level: Int) throws -> [Int]
   {
      guard let rules = transform.training, let species = species.first(where: { $0.name == foe }) else
      {
         return training
      }

      var values = training
      var total = values.reduce(0, +)

      for (place, field) in rules.yields.enumerated() where field != BattleChecks.NONE8
      {
         let yield = species.fields[species_fields[field].name] ?? 0

         guard yield != 0, let formula = ruleset.formulas[rules.gain] else
         {
            continue
         }

         let wished = try formula.run([yield, values[place], total, level])
         let gain = max(0, min(wished, rules.total_cap - total, rules.stat_cap - values[place]))
         values[place] += gain
         total += gain
      }

      return values
   }
}
