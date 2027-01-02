/// What a trigger makes of a creature, and what winning trains (the previews of the species' transformations).
public enum GrowthPreview
{
   /// A rule and what becomes of it.
   public struct Rule
   {
      /// What it belongs to, its condition and its triggers.
      public let owner: String
      public let when: String
      public let on: [String]

      /// Whether the trigger is one of its own, and whether the condition holds.
      public let listens: Bool
      public let holds: Bool
   }

   /// What a trigger does.
   public struct Result
   {
      /// The change in words.
      public let text: String
      public let rules: [Rule]
   }

   private static func text(_ change: CreaturePreview.Change?) -> String
   {
      switch change
      {
         case nil:
            return "nothing happens"

         case .blocked:
            return "blocked (the structure's blocked expression holds)"

         case .form(let name, let number):
            return "takes the form \(name) (form \(number))"

         case .species(let into, let also, let takes_item):
            return "becomes \(into)" + (also.map { " (and \($0) joins the party)" } ?? "") +
                   (takes_item ? ", using up the held item" : "")
      }
   }

   /// What a trigger does to a creature of a species, and every rule of the species with whether it holds.
   /// - Parameters:
   ///   - roles: the record's values; it has level 1 and otherwise 0 without them.
   ///   - context: the structure's own values, as numbers or names; the others are their defaults.
   public static func result(_ project: BattleProject, _ species: String, _ roles: [(String, Json)], _ trigger: String,
                             item: String? = nil, context: [(String, Json)] = []) throws -> Result
   {
      let battle = try project.compiled()
      let growth = battle.transform

      guard GrowthRules.TRIGGERS.contains(trigger) else
      {
         throw DocumentError("trigger: one of \(BattleChecks.listed(GrowthRules.TRIGGERS)) " +
                             "(got \(JsonText.repr(trigger)))")
      }

      if let item, !battle.names["items"].contains(item)
      {
         throw DocumentError("no item \(JsonText.repr(item))")
      }

      guard let own = growth.species.first(where: { $0.name == species }) else
      {
         throw DocumentError("no species \(JsonText.repr(species))")
      }

      for (name, value) in context
      {
         guard let found = growth.transformation.contexts.first(where: { $0.name == name }) else
         {
            let known = BattleEditing.listed(growth.transformation.contexts.map(\.name))
            throw DocumentError("no context value \(JsonText.repr(name)) (Structure > Growth: \(known))")
         }

         if let text = value.text, !found.values.contains(text)
         {
            throw DocumentError("\(name): one of \(BattleChecks.listed(found.values)) (got \(JsonText.repr(text)))")
         }
      }

      let creature = CreaturePreview(battle, JsonObject([("species", .string(species)), ("level", 1)] + roles))
      let values = Dictionary(context) { $1 }
      let bit = 1 << GrowthRules.TRIGGERS.firstIndex(of: trigger)!
      let inputs = try creature.condition_values(trigger, item: item, context: values)
      let owned = (growth.blocked.map { [($0, growth.rules[$0].triggers)] } ?? []) +
                  own.transforms.map { ($0.rule, $0.triggers) } +
                  own.forms.compactMap { form in form.rule.map { ($0, form.triggers) } } +
                  (own.base_rule.map { [($0, own.base_triggers)] } ?? [])
      let rules = try owned.map { number, triggers in
         let rule = growth.rules[number]
         return Rule(owner: rule.owner, when: rule.expr, on: rule.on, listens: triggers & bit != 0,
                     holds: try rule.holds(inputs))
      }

      return Result(text: text(try creature.change(trigger, item: item, context: values)), rules: rules)
   }

   /// The training values of every stat before and after a win.
   public struct Training
   {
      public let before: [Int]
      public let after: [Int]
      public let gain: [Int]
      public let stats: [String]
   }

   /// What defeating one foe trains.
   /// - Parameters:
   ///   - level: the winner's own level.
   ///   - training: its values before, one for each stat; 0 without them.
   public static func training(_ project: BattleProject, foe: String, level: Int,
                               _ training: [Int]? = nil) throws -> Training
   {
      let battle = try project.compiled()
      let stats = battle.stats.map(\.name)

      guard battle.transform.training != nil else
      {
         throw DocumentError("the structure has no training (Structure > Growth)")
      }

      guard battle.species.contains(where: { $0.name == foe }) else
      {
         throw DocumentError("no species \(JsonText.repr(foe))")
      }

      let before = training ?? stats.map { _ in 0 }

      guard before.count == stats.count else
      {
         throw DocumentError("one training value per stat (\(stats.joined(separator: " ")))")
      }

      try project.check_level(level)
      let after = try battle.training_gain(before, foe: foe, level: level)
      return Training(before: before, after: after, gain: zip(after, before).map { $0 - $1 }, stats: stats)
   }
}
