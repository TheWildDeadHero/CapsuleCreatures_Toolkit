/// The training values stats gain in battle (Structure > Training). Changes run inside `BattleProject.edit`.
public enum TrainingEdits
{
   static let SECTION_KEY = "training"
   static let GAIN_KEY = "gain"
   static let STAT_CAP_KEY = "stat_cap"
   static let TOTAL_CAP_KEY = "total_cap"
   static let YIELDS_KEY = "yields"
   static let POINT_KEY = "point"
   private static let FIELDS = [GAIN_KEY, STAT_CAP_KEY, TOTAL_CAP_KEY, POINT_KEY]
   private static let TRAINING_ROLE = "stat_training"
   private static let DISABLED = "the structure has no training (enable it first)"

   /// What the gain formula takes, in order, and the highest training value of one stat.
   public static let GAIN_ARGUMENTS = BattleTraining.TRAIN_GAIN_ARGS
   public static let MAX_TRAINING = BattleTraining.MAX_TRAINING

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func given(_ project: BattleProject) -> JsonObject? { project.section(SECTION_KEY) }

   /// The section with the caps the engine compiled, or nil without training.
   public static func section(_ project: BattleProject) -> JsonObject?
   {
      guard let given = given(project) else
      {
         return nil
      }

      let compiled = (try? project.compiled())?.transform.training

      return JsonObject([
         (GAIN_KEY, given[GAIN_KEY]),
         (STAT_CAP_KEY, compiled.map { .int($0.stat_cap) } ?? given[STAT_CAP_KEY]),
         (TOTAL_CAP_KEY, compiled.map { .int($0.total_cap) } ?? given[TOTAL_CAP_KEY]),
         (YIELDS_KEY, .object(given.child(YIELDS_KEY)?.copy() ?? JsonObject())), (POINT_KEY, given[POINT_KEY])])
   }

   /// The highest cap of one stat: what the record's training role holds, at most the engine's.
   public static func stat_cap_max(_ project: BattleProject) -> Int
   {
      guard let width = RecordEdits.rows(project).first(where: { $0.name == TRAINING_ROLE })?.width else
      {
         return 0
      }

      return min((1 << width) - 1, MAX_TRAINING)
   }

   /// The ruleset's formulas that take as many arguments as the gain.
   public static func gain_formulas(_ project: BattleProject) -> [String]
   {
      let formulas = project.ruleset.data.child("formulas")

      return RulesetFormulas.named(project).filter { name in
         let arguments = formulas?.child(name)?["args"]
         return (arguments?.array?.count ?? arguments?.object?.count) == GAIN_ARGUMENTS.count
      }
   }

   /// The ruleset's points each gain may go through in battle.
   public static func points(_ project: BattleProject) -> [String]
   {
      return (try? project.compiled())?.pipelines.points.keys ?? []
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func enabled(_ project: BattleProject) throws -> JsonObject
   {
      guard let section = given(project) else
      {
         throw DocumentError(DISABLED)
      }

      return section
   }

   /// Gives the game training values, gained by a formula of the ruleset.
   public static func enable(_ project: BattleProject, gain: String) throws
   {
      guard given(project) == nil else
      {
         throw DocumentError("the structure already has training (set its gain instead)")
      }

      try project.guarded { project.data_of(SECTION_KEY)[SECTION_KEY] = [GAIN_KEY: .string(gain)] }
   }

   /// Removes the training; the species' fields for its yields stay.
   public static func disable(_ project: BattleProject) throws
   {
      try project.guarded { project.data_of(SECTION_KEY).remove(SECTION_KEY) }
   }

   /// Sets the gain formula, a cap or the point each gain goes through; null leaves it to the engine.
   public static func set(_ project: BattleProject, _ field: String, _ value: Json) throws
   {
      let section = try enabled(project)

      guard FIELDS.contains(field) else
      {
         throw DocumentError("a training field is one of \(BattleChecks.listed(FIELDS)) (got \(JsonText.repr(field)))")
      }

      guard [GAIN_KEY, POINT_KEY].contains(field) || value.is_null || value.integer != nil else
      {
         throw DocumentError("\(field): a whole number (got \(JsonText.repr(value)))")
      }

      try project.guarded { section.set(field, value.present) }
   }

   /// Names the species field that holds what a stat gains; nil for a stat that gains nothing.
   public static func set_yield(_ project: BattleProject, _ stat: String, _ field: String?) throws
   {
      let section = try enabled(project)
      let stats = project.stat_names

      guard stats.contains(stat) else
      {
         throw DocumentError("no stat \(JsonText.repr(stat)) (\(BattleChecks.listed(stats)))")
      }

      if let field, !SpeciesFieldEdits.names(project).contains(field)
      {
         throw DocumentError("no species field \(JsonText.repr(field)) (Structure > Species fields)")
      }

      try project.guarded {
         let yields = section.child(YIELDS_KEY)?.shallow_copy() ?? JsonObject()
         yields.set(stat, field.map(Json.string))
         let ordered = JsonObject(stats.filter(yields.has).map { ($0, yields[$0]) })
         section.set(YIELDS_KEY, ordered.count == 0 ? .none : .some(.object(ordered)))
      }
   }

   /// Follows a species field's rename into the yields.
   static func follow_field(_ data: JsonObject, _ old: String, to new: String?)
   {
      let yields = data.child(SECTION_KEY)?.child(YIELDS_KEY)
      var walk = ReferenceWalk(old, to: new)
      yields?.keys.forEach { walk.value(yields, $0, $0) }
   }
}
