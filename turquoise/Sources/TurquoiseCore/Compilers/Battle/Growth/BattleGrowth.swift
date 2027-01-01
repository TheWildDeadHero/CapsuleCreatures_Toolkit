/// How a game's creatures change and train (the engine's tools/battlec/growth.py, compile_growth_rules).
public struct BattleGrowth
{
   public let transformation: Transformation
   public let training: BattleTraining?

   /// Every condition; other parts name them by number.
   public internal(set) var rules: [GrowthRules.Rule]

   /// The changes and forms of the species, in the compiled species' order.
   public let species: [GrowthSpecies]

   public let form_names: [String]

   /// The condition that stops every change.
   public let blocked: Int?

   /// The kept roles that follow the species again after a change.
   public let rederive: [String]

   /// What the conditions read; the field actions add to it.
   public internal(set) var scope: WhenScope

   /// What the section's checks read.
   struct Context
   {
      let layout: RecordLayout
      let stats: [BattleStats.Stat]
      let species: [BattleSpecies.Species]
      let fields: [SpeciesFields.Field]
      let types: BattleNames
      let passives: BattleNames
      let items: [String]
      let ruleset: Ruleset
      let ruleset_name: String
      let rules: BattleRules
      let passive_slots: Int
      let types_per_species: Int
      let generation: [BattleProgression.GenerationEntry]
   }

   init(_ battle: JsonObject, _ context: Context, structure_where: String, _ where_: String) throws
   {
      transformation = try Transformation(battle["transformation"], context.layout, structure_where)
      let rules = context.rules
      let constants = context.ruleset.constant_values.merging(["STAT_CAP": rules.stat_cap,
                                                               "LEVEL_MAX": rules.level_max]) { $1 }
      let source = WhenScope.Source(layout: context.layout, stats: context.stats, fields: context.fields,
                                    contexts: transformation.contexts, items: context.items, constants: constants)
      scope = try WhenScope(source, "\(structure_where): transformation")

      let stats = context.stats.map(\.name)
      let own = GrowthSpecies.Context(species: context.species, types: context.types, passives: context.passives,
                                      scope: scope, transformation: transformation, stats: stats,
                                      passive_slots: context.passive_slots,
                                      types_per_species: context.types_per_species)
      let entries = battle.array("species")?.items ?? []
      var found: [GrowthRules.Rule] = []
      var species = try context.species.map { made in
         let index = entries.lastIndex { $0.object?.text("name") == made.name }!
         return try GrowthSpecies(entries[index].object!, made, own, &found,
                                  "\(where_): species[\(index)] (\(made.name))")
      }

      if transformation.blocked_text.is_null
      {
         blocked = nil
      }
      else
      {
         var rule = try GrowthRules.rule(transformation.blocked_text, on: nil, scope,
                                         "\(structure_where): transformation.blocked")
         rule.owner = "blocked"
         found.append(rule)
         blocked = found.count - 1
      }

      guard found.count <= GrowthRules.MAX_RULES else
      {
         throw ManifestError("\(where_): more than \(GrowthRules.MAX_RULES) growth rules")
      }

      let names = GrowthSpecies.form_names(entries)

      guard names.count <= GrowthSpecies.MAX_FORM_NAMES else
      {
         throw ManifestError("\(where_): more than \(GrowthSpecies.MAX_FORM_NAMES) distinct form names")
      }

      for index in species.indices
      {
         for form in species[index].forms.indices
         {
            species[index].forms[form].name_id = names.firstIndex(of: species[index].forms[form].name)!
         }
      }

      let training = BattleTraining.Context(ruleset: context.ruleset, ruleset_name: context.ruleset_name, stats: stats,
                                            fields: context.fields, layout: context.layout,
                                            level_max: rules.level_max)
      self.training = battle["training"].is_null ? nil
                                                 : try BattleTraining(battle["training"], training, structure_where)
      self.rules = found
      self.species = species
      form_names = names
      rederive = BattleGrowth.species_roles(context, form_role: transformation.form_role_name)
   }

   /// The kept roles whose expressions read the species or the form.
   private static func species_roles(_ context: Context, form_role: String?) -> [String]
   {
      return context.generation.filter { entry in
         guard let formula = entry.formula, context.layout.role_info(entry.role) != nil else
         {
            return false
         }

         return formula.used.contains { $0.hasPrefix(BattleProgression.SPECIES_PREFIX) || $0 == form_role }
      }.map(\.role)
   }
}
