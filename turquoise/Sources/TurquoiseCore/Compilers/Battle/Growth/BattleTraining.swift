/// What a creature gains by winning (parts of the engine's tools/battlec/growth.py).
public struct BattleTraining
{
   /// What the engine passes to the gain's formula, in order.
   public static let TRAIN_GAIN_ARGS = ["yield", "value", "total", "level"]
   public static let MAX_TRAINING = 0xFF
   public static let MAX_TOTAL_CAP = BattleChecks.U16_MAX
   private static let TRAINING_ROLE = "stat_training"
   private static let KEYS: Set = ["gain", "stat_cap", "total_cap", "yields", "point"]

   /// The gain's formula.
   public let gain: String
   public let stat_cap: Int
   public let total_cap: Int

   /// The species field each stat's gain comes from.
   public let yields: [Int]

   /// The point each gain goes through.
   public let point: String?

   /// What the checks read.
   struct Context
   {
      let ruleset: Ruleset
      let ruleset_name: String
      let stats: [String]
      let fields: [SpeciesFields.Field]
      let layout: RecordLayout
      let level_max: Int
   }

   init(_ value: Json, _ context: Context, _ where_: String) throws
   {
      let place = "\(where_): training"
      let given = try BattleChecks.keys(value, BattleTraining.KEYS, place)
      let (layout, name) = (context.layout, context.ruleset_name)

      guard layout.role_info(BattleTraining.TRAINING_ROLE) != nil else
      {
         throw ManifestError("\(place): training values live in the stat_training role, which the layout does not hold")
      }

      let top = min(layout.role_max_value(BattleTraining.TRAINING_ROLE), BattleTraining.MAX_TRAINING)
      stat_cap = try BattleChecks.integer(given.get("stat_cap", missing: .int(top)), 0, top, "\(place).stat_cap")
      let total = min(stat_cap * context.stats.count, BattleTraining.MAX_TOTAL_CAP)
      total_cap = try BattleChecks.integer(given.get("total_cap", missing: .int(total)), 0,
                                           BattleTraining.MAX_TOTAL_CAP, "\(place).total_cap")
      let arguments = BattleTraining.TRAIN_GAIN_ARGS
      let shown = BattleChecks.listed(arguments)
      let formulas = context.ruleset.named_formulas

      guard let gain = given.text("gain"), let formula = formulas[gain] else
      {
         throw ManifestError("\(place).gain: names a formula of \(name) with \"args\" (\(shown)); its named " +
                             "formulas: \(formulas.is_empty ? "none" : BattleChecks.listed(formulas.keys))")
      }

      guard formula.inputs.count == arguments.count else
      {
         throw ManifestError("\(name): \(gain) takes \(formula.inputs.count) args; the training gain takes (\(shown))")
      }

      let (yields, top_yield) = try BattleTraining.yields(given, context, place)
      let needs = [ValueRange(0, top_yield), ValueRange(0, stat_cap), ValueRange(0, total_cap),
                   ValueRange(1, context.level_max)]

      for (index, need) in needs.enumerated()
      {
         let input = formula.inputs[index]
         let have = formula.ranges[input]!

         guard have.holds(need) else
         {
            throw ManifestError("\(name): \(gain) (training gain): input \(JsonText.repr(input)) " +
                                "(\(arguments[index])) must cover \(need.words) (the engine passes values in that " +
                                "range); it declares \(have.words)")
         }
      }

      let most = BattleTraining.MAX_TRAINING

      guard ValueRange(-most, most).holds(formula.range) else
      {
         throw ManifestError("\(name): \(gain) (training gain): range must lie within [\(-most), \(most)]")
      }

      let points = context.ruleset.points.keys

      guard given["point"].is_null || points.contains(given.text("point") ?? "") else
      {
         let known = points.isEmpty ? "none declared" : BattleChecks.listed(points)
         throw ManifestError("\(place).point: names a point of \(name) (\(known)), got " +
                             JsonText.repr(given["point"]))
      }

      self.gain = gain
      self.yields = yields
      point = given.text("point")
   }

   private static func yields(_ given: JsonObject, _ context: Context, _ where_: String) throws -> ([Int], Int)
   {
      guard let entries = given.get("yields", missing: .object(JsonObject())).object else
      {
         throw ManifestError("\(where_).yields: {stat: species field}")
      }

      var found = Array(repeating: BattleChecks.NONE8, count: context.stats.count)
      var top = 0

      for (name, value) in entries.entries
      {
         guard let stat = context.stats.firstIndex(of: name) else
         {
            throw ManifestError("\(where_).yields.\(name): not a stat (\(BattleChecks.listed(context.stats)))")
         }

         guard let field = context.fields.firstIndex(where: { $0.name == value.text }) else
         {
            let known = context.fields.isEmpty ? "none declared" : BattleChecks.listed(context.fields.map(\.name))
            throw ManifestError("\(where_).yields.\(name): \(JsonText.repr(value)) is not a species field (\(known); " +
                                "species_fields)")
         }

         found[stat] = field
         top = max(top, context.fields[field].max)
      }

      return (found, top)
   }
}
