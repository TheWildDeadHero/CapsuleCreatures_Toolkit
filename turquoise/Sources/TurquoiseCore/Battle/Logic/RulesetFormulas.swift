import Foundation

/// The ruleset's formulas: the engine's slots, the named ones pipelines call, and the stats'. Changes run inside
/// `BattleProject.edit_ruleset`.
public enum RulesetFormulas
{
   private static let STATS_KEY = "stat_formulas"
   private static let FORMULAS_KEY = "formulas"
   private static let ARGUMENTS_KEY = "args"

   /// A formula with the values it can have.
   public struct Row
   {
      public let slot: String

      /// What it computes, and what it is limited to.
      public let bounds: ValueRange
      public let range: ValueRange

      /// Whether the limit ever changes a result.
      public let clamp_active: Bool
      public let expr: String
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The formulas the battle's stats name.
   public static func stat_formulas(_ project: BattleProject) -> [String]
   {
      return project.ruleset.data.child(STATS_KEY)?.keys ?? []
   }

   /// The formulas with arguments, which pipelines call like functions.
   public static func named(_ project: BattleProject) -> [String]
   {
      let formulas = project.ruleset.data.child(FORMULAS_KEY)
      return formulas?.keys.filter { formulas?.child($0)?.has(ARGUMENTS_KEY) == true } ?? []
   }

   /// Every formula the ruleset has or can have.
   public static func slots(_ project: BattleProject) -> [String]
   {
      let first = RulesetLanguage.FORMULA_SLOTS.keys + named(project)
      return first + stat_formulas(project).filter { !first.contains($0) }
   }

   private static func section(_ project: BattleProject, _ slot: String) -> String
   {
      return stat_formulas(project).contains(slot) ? STATS_KEY : FORMULAS_KEY
   }

   /// A formula as the ruleset writes it, or an empty object.
   public static func formula(_ project: BattleProject, _ slot: String) -> JsonObject
   {
      return project.ruleset.data.child(section(project, slot))?.child(slot) ?? JsonObject()
   }

   /// The inputs a formula takes, or nil when there is no such formula.
   private static func input_names(_ project: BattleProject, _ slot: String) -> [String]?
   {
      if let inputs = RulesetLanguage.FORMULA_SLOTS[slot]
      {
         return inputs
      }

      if named(project).contains(slot)
      {
         return formula(project, slot).array(ARGUMENTS_KEY)?.texts ?? []
      }

      return stat_formulas(project).contains(slot) ? RulesetLanguage.STAT_INPUTS : nil
   }

   /// The inputs a formula takes with their declared ranges.
   public static func inputs(_ project: BattleProject, _ slot: String) -> [(name: String, range: [Json]?)]
   {
      let ranges = project.ruleset.data.child("inputs")
      return (input_names(project, slot) ?? []).map { ($0, ranges?.array($0)?.items) }
   }

   // -- computing ----------------------------------------------------------------------------------------------------

   private static func compiled(_ project: BattleProject) throws -> Ruleset
   {
      return try Ruleset(.object(Manifests.strip(project.ruleset.data)), Files.name(of: project.ruleset.path))
   }

   /// Every formula with what it computes and what it is limited to.
   public static func report(_ project: BattleProject) -> (rows: [Row], problem: String?)
   {
      do
      {
         let ruleset = try compiled(project)
         let formulas = Array(ruleset.formulas.entries) + Array(ruleset.stat_formulas.entries)
         return (formulas.map { slot, formula in
            Row(slot: slot, bounds: formula.bounds, range: formula.range,
                clamp_active: formula.bounds.lo < formula.range.lo || formula.bounds.hi > formula.range.hi,
                expr: formula.expression)
         }, nil)
      }
      catch
      {
         return ([], words(for: error))
      }
   }

   /// A formula's result, inside its range.
   public static func value(_ project: BattleProject, _ slot: String, _ inputs: [String: Int]) throws -> Int
   {
      do
      {
         let ruleset = try compiled(project)

         guard let names = input_names(project, slot), let formula = ruleset.formula(slot) else
         {
            throw DocumentError("unknown formula \(JsonText.repr(slot))")
         }

         let missing = names.filter { inputs[$0] == nil }

         guard missing.isEmpty else
         {
            throw DocumentError("\(slot) needs \(BattleChecks.listed(missing))")
         }

         return try formula.run(inputs)
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// A creature's stats as the engine computes them.
   /// - Parameter genes: One value for each stat, like `training` and `awaken`, each inside its role's width.
   public static func stats(_ project: BattleProject, _ species: String, level: Int, genes: [Int]? = nil,
                            training: [Int]? = nil, trait: String? = nil, awaken: [Int]? = nil) throws -> [Int]
   {
      let compiled = try project.compiled()

      guard compiled.species.contains(where: { $0.name == species }) else
      {
         throw DocumentError("no species \(JsonText.repr(species))")
      }

      if let trait, !compiled.names["traits"].contains(trait)
      {
         throw DocumentError("no trait \(JsonText.repr(trait))")
      }

      try project.check_level(level)
      let given = [("gene", genes), ("training", training), ("awaken", awaken)]
      try RecordEdits.check_stat_inputs(project, given.compactMap { name, list in list.map { (name, $0) } })
      return try compiled.stats(of: species, level: level, genes: genes ?? [], training: training ?? [],
                                awaken: awaken ?? [], trait: trait)
   }

   // -- editing ------------------------------------------------------------------------------------------------------

   /// Changes a formula's expression, limits or arguments, or adds one. A stat formula stays one, an engine slot takes
   /// no arguments, and any other name is a named formula.
   public static func set(_ project: BattleProject, _ slot: String, expr: String? = nil, lowest: Int? = nil,
                          highest: Int? = nil, args: [String]? = nil) throws
   {
      if let problem = args?.compactMap(ExpressionNames.input_problem).first
      {
         throw DocumentError("\(slot): \(problem)")
      }

      let is_stat = stat_formulas(project).contains(slot)
      let is_named = !is_stat && !RulesetLanguage.FORMULA_SLOTS.contains(slot)

      guard args == nil || is_named else
      {
         throw DocumentError("\(slot): only a named formula takes arguments (its inputs are the engine's)")
      }

      guard !is_named || RulesetLanguage.is_formula_name(slot) else
      {
         throw DocumentError("\(JsonText.repr(slot)): a formula name is a lower-case identifier")
      }

      let section = project.ruleset.data.child_or_new(section(project, slot))

      if !section.has(slot)
      {
         section[slot] = ["expr": "0", "range": [0, 0]]
      }

      let formula = section.child_or_new(slot)

      if is_named, !formula.has(ARGUMENTS_KEY)
      {
         formula[ARGUMENTS_KEY] = []
      }

      if let args
      {
         formula[ARGUMENTS_KEY] = .strings(args)
      }

      if let expr
      {
         formula["expr"] = .string(expr)
      }

      var range = formula.array("range")?.items ?? [0, 0]
      range[0] = lowest.map(Json.int) ?? range[0]
      range[1] = highest.map(Json.int) ?? range[1]
      formula["range"] = .array(JsonArray(range))
   }

   /// Whether an expression calls a formula.
   private static func calls(_ text: String, _ name: String) -> Bool
   {
      let pattern = "\\b\(NSRegularExpression.escapedPattern(for: name))\\s*\\("
      return text.range(of: pattern, options: .regularExpression) != nil
   }

   /// What calls a named formula: pipeline steps, other formulas, resources, moves' costs and the training.
   public static func users(_ project: BattleProject, _ name: String) -> [String]
   {
      let data = project.ruleset.data
      var found: [String] = []

      for (pipeline, steps) in data.child("pipelines").map({ Array($0.entries) }) ?? []
      {
         for (index, step) in (steps.array?.items ?? []).enumerated()
         {
            let texts = ["expr", "span"].map { step.object?.get($0, missing: "").words ?? "" }

            if calls(texts.joined(separator: " "), name)
            {
               found.append("pipeline \(pipeline) step \(index)")
            }
         }
      }

      for (other, formula) in data.child(FORMULAS_KEY).map({ Array($0.entries) }) ?? [] where other != name
      {
         if calls(formula.object?.get("expr", missing: "").words ?? "", name)
         {
            found.append("formula \(other)")
         }
      }

      for resource in project.rows("resources")
      {
         found += ["max", "regen"].filter { resource.text($0) == name }
                                  .map { "resource \(resource["name"].words) \($0)" }
      }

      for move in project.rows("moves")
      {
         let costs = move.child("cost").map { Array($0.entries) } ?? []
         found += costs.filter { $0.1.text == name }.map { "move \(move["name"].words) cost \($0.0)" }
      }

      return found + (project.section("training")?.text("gain") == name ? ["training gain"] : [])
   }

   /// Removes a named formula nothing calls.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let known = named(project)

      guard known.contains(name) else
      {
         throw DocumentError("no named formula \(JsonText.repr(name)) (named formulas: \(BattleEditing.listed(known)))")
      }

      let users = users(project, name)

      guard users.isEmpty else
      {
         let shown = users.prefix(BattleEditing.REFERENCES_SHOWN)
         throw DocumentError("formula \(JsonText.repr(name)) is still called by: \(BattleChecks.listed(shown))")
      }

      project.ruleset.data.child(FORMULAS_KEY)?.remove(name)
   }
}
