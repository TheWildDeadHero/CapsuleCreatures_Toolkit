/// The result rules of a way to combine creatures: which species comes out, and when. Changes run inside
/// `BattleProject.edit`.
public enum CombineRuleEdits
{
   private static let RESULTS_KEY = "results"
   private static let WHEN_KEY = "when"
   private static let CHANCE_KEY = "chance"
   private static let WEIGHT_KEY = "weight"
   private static let PARTS: Set = [WHEN_KEY, CHANCE_KEY, WEIGHT_KEY, "recipe", "result", "table", "pick", "expression"]

   /// The weight of a rule that names none.
   private static let DEFAULT_WEIGHT = 1

   public static let KINDS = CombineRule.RULE_KINDS
   public static let PICK_ELSE = CombineRule.PICK_ELSE

   /// The order of a pick that is no species field: the species' own.
   public static let ORDER_INDEX = CombineRule.ORDER_INDEX

   /// What a rule's chance is out of without a number of its own, and the highest.
   public static let DEFAULT_OUT_OF = CombineRule.DEFAULT_OUT_OF
   public static let MAX_OUT_OF = CombineRule.MAX_OUT_OF

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func rules(of method: JsonObject) -> [JsonObject] { CombineEdits.rules(of: method) }

   /// Which species of a group a pick takes.
   /// - Parameter offers: whether the method offers its results, which allows every one of the group.
   public static func pick_choices(offers: Bool = true) -> [String]
   {
      return CombineRule.PICK_CHOICES.filter { offers || $0 != CombineRule.EVERY }
   }

   /// A rule's kind, or nothing for a broken one.
   public static func kind(of rule: JsonObject) -> String { KINDS.first(where: rule.has) ?? "" }

   private static func rule(_ project: BattleProject, _ name: String, _ index: Int) throws -> JsonObject
   {
      let rules = rules(of: try CombineEdits.method(project, name))

      guard rules.indices.contains(index) else
      {
         throw DocumentError("rule \(index): \(name) has rules 0 to \(rules.count - 1)")
      }

      return rules[index]
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Adds a rule: a recipe with its result, a table with a pick, or an expression.
   public static func add(_ project: BattleProject, _ name: String, _ rule: JsonObject, at index: Int? = nil) throws
   {
      let method = try CombineEdits.method(project, name)

      guard rules(of: method).count < CombineMethod.MAX_RULES else
      {
         throw DocumentError("at most \(CombineMethod.MAX_RULES) rules")
      }

      guard !kind(of: rule).isEmpty else
      {
         throw DocumentError("a rule is one of \(BattleChecks.listed(KINDS))")
      }

      try project.guarded {
         let list = method.array_or_new(RESULTS_KEY)
         list.items.insert(.object(rule.copy()), at: BattleEditing.place(index, in: list.count))
      }
   }

   /// Removes a rule; the last one stays.
   public static func remove(_ project: BattleProject, _ name: String, _ index: Int) throws
   {
      let method = try CombineEdits.method(project, name)
      let removed = try rule(project, name, index)

      guard rules(of: method).count > 1 else
      {
         throw DocumentError("a method needs a result rule")
      }

      try project.guarded { method.array(RESULTS_KEY)?.items.removeAll { $0.object === removed } }
   }

   /// Moves a rule up or down; the first that matches counts.
   public static func move(_ project: BattleProject, _ name: String, _ index: Int, by delta: Int) throws
   {
      let moved = try rule(project, name, index)
      let method = try CombineEdits.method(project, name)
      let rules = rules(of: method)

      guard rules.indices.contains(index + delta) else
      {
         return
      }

      try project.guarded { method.array(RESULTS_KEY)?.swap(moved, rules[index + delta]) }
   }

   /// Writes parts of a rule: when, chance, weight, recipe, result, table, pick and expression. Null or an empty text
   /// takes a part out.
   public static func set(_ project: BattleProject, _ name: String, _ index: Int, _ parts: [(String, Json)]) throws
   {
      let changed = try rule(project, name, index)
      let unknown = Set(parts.map(\.0)).subtracting(PARTS)

      guard unknown.isEmpty else
      {
         throw DocumentError("unknown rule part(s) \(BattleChecks.listed(unknown.sorted()))")
      }

      try project.guarded {
         for (key, value) in parts
         {
            changed.set(key, value.text == "" ? .none : .some(value.copy()))
         }
      }
   }

   /// Writes a rule's chance; without an expression the rule always counts.
   public static func set_chance(_ project: BattleProject, _ name: String, _ index: Int, _ given: String?,
                                 out_of: Int? = nil) throws
   {
      guard let text = given?.trimmed, !text.isEmpty else
      {
         return try set(project, name, index, [(CHANCE_KEY, .null)])
      }

      let chance = JsonObject([("value", .string(text))])

      if let out_of, out_of != DEFAULT_OUT_OF
      {
         chance["out_of"] = .int(out_of)
      }

      try set(project, name, index, [(CHANCE_KEY, .object(chance))])
   }

   /// A rule's weight from text: a number or an expression; null is the engine's own.
   public static func weight(_ text: String?) -> Json
   {
      let value = CombineText.number_or_name(text?.trimmed ?? "")
      return value.text == "" || value.integer == DEFAULT_WEIGHT ? .null : value
   }

   /// Writes a rule's weight among the results the method offers.
   public static func set_weight(_ project: BattleProject, _ name: String, _ index: Int, _ text: String?) throws
   {
      try set(project, name, index, [(WEIGHT_KEY, weight(text))])
   }
}
