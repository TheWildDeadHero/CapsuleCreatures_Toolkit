/// A ruleset checked against a battle: what every step, point and output can reach.
public struct BoundRuleset
{
   /// A point with its range worked out.
   public struct Point
   {
      public let point: Ruleset.Point

      /// The range its handlers' result is moved into.
      public let range: ValueRange
   }

   /// A step with what it can reach.
   public struct Step
   {
      public let step: Ruleset.Step

      /// What its variable can hold after it.
      public let bounds: ValueRange

      /// What its expression alone can reach, for a step that sets a variable.
      public let analysed: ValueRange?

      /// The range the result is moved into, or nil.
      public let range: ValueRange?

      /// Whether a result can lie outside that range.
      public var clamp_active: Bool
      {
         guard let range, let analysed else
         {
            return false
         }

         return !range.holds(analysed)
      }
   }

   /// A pipeline with what its variables can hold at the end.
   public struct Pipeline
   {
      public let contract: PipelineContract
      public let steps: [Step]
      public let ranges: [String: ValueRange]
   }

   /// What a run of a pipeline did.
   public struct Run
   {
      /// The outputs.
      public let outputs: OrderedMap<String, Int>

      /// Every variable at the end.
      public let variables: [String: Int]

      /// The value of each step's variable after it.
      public let trace: [Int]
   }

   public let ruleset: Ruleset
   public let battle: BattleValues

   /// The ruleset's constants and the battle's.
   public let constants: [String: Int]

   public let points: OrderedMap<String, Point>
   public let pipelines: OrderedMap<String, Pipeline>

   /// Runs the ruleset's formulas in this battle.
   var runner: FormulaRunner { FormulaRunner(formulas: ruleset.named_formulas, battle: battle) }

   /// The neutral battle a ruleset is checked against on its own: its own highest level and stat.
   public static func neutral_battle(_ ruleset: Ruleset) -> BattleValues
   {
      var battle = BattleValues.NEUTRAL

      if let level = ruleset.inputs["level"]
      {
         battle.level_max = max(1, min(level.hi, battle.level_max))
      }

      if let highest = ruleset.stat_formulas.values.map(\.range.hi).max()
      {
         battle.stat_cap = max(1, min(highest, battle.stat_cap))
      }

      return battle
   }

   /// Checks a ruleset's points and pipelines against a battle (a neutral one when none is given).
   public init(_ ruleset: Ruleset, _ given: BattleValues? = nil, _ where_: String = "ruleset") throws
   {
      let battle = given ?? BoundRuleset.neutral_battle(ruleset)
      let constants = ruleset.constant_values.merging(["STAT_CAP": battle.stat_cap, "LEVEL_MAX": battle.level_max]) {
         $1
      }

      self.ruleset = ruleset
      self.battle = battle
      self.constants = constants

      let points = OrderedMap(try ruleset.points.entries.map { name, point in
         (name, Point(point: point, range: try Ruleset.range(point.range_spec, constants,
                                                             "\(where_): points.\(name).range")))
      })

      let inputs = battle.pipeline_inputs()
      let context = FormulaRunner(formulas: ruleset.named_formulas, battle: battle)

      self.points = points
      pipelines = OrderedMap(try ruleset.pipelines.entries.map { name, pipeline in
         (name, try BoundRuleset.bind(pipeline, inputs[name] ?? [:], constants, points, context,
                                      "\(where_): pipelines.\(name)"))
      })
   }

   private static func bind(_ pipeline: Ruleset.Pipeline, _ inputs: [String: ValueRange], _ constants: [String: Int],
                            _ points: OrderedMap<String, Point>, _ context: FormulaRunner,
                            _ where_: String) throws -> Pipeline
   {
      var ranges = inputs
      var steps: [Step] = []

      for (index, step) in pipeline.steps.enumerated()
      {
         let bound = try bind(step, ranges, constants, points, context, "\(where_)[\(index)]")
         ranges[step.variable] = bound.bounds
         steps.append(bound)
      }

      for (output, wanted) in pipeline.contract.outputs.entries
      {
         let have = ranges[output] ?? ValueRange(0, 0)

         guard wanted.holds(have) else
         {
            throw RulesetError("\(where_): output \(output) can reach \(have.words); the engine needs \(wanted.words)")
         }
      }

      return Pipeline(contract: pipeline.contract, steps: steps, ranges: ranges)
   }

   private static func bind(_ step: Ruleset.Step, _ ranges: [String: ValueRange], _ constants: [String: Int],
                            _ points: OrderedMap<String, Point>, _ context: FormulaRunner,
                            _ where_: String) throws -> Step
   {
      if let point = step.point
      {
         // Untouched without a handler, else moved into the point's range.
         let have = ranges[step.variable] ?? ValueRange(0, 0)
         return Step(step: step, bounds: have.joined(points[point]!.range), analysed: nil, range: nil)
      }

      let found = try FormulaBounds(where_: where_, ranges: ranges, constants: constants, context: context)
                         .range(of: step.tree!)

      if step.kind == .roll
      {
         guard found.hi <= RulesetLanguage.DRAW_SPAN else
         {
            throw RulesetError("\(where_): span can reach \(found.hi) (at most \(RulesetLanguage.DRAW_SPAN))")
         }

         return Step(step: step, bounds: ValueRange(0, max(0, found.hi - 1)), analysed: nil, range: nil)
      }

      guard let spec = step.range_spec else
      {
         return Step(step: step, bounds: found, analysed: found, range: nil)
      }

      let range = try Ruleset.range(spec, constants, "\(where_).range")
      return Step(step: step, bounds: ValueRange(range.clamp(found.lo), range.clamp(found.hi)), analysed: found,
                  range: range)
   }

   /// Runs a pipeline as the engine does.
   /// - Parameters:
   ///   - inputs: The inputs by name; the stage numbers may be left out.
   ///   - roll: The number drawn below a span.
   ///   - types: The factors of the target's types in 8-bit fixed point, or nil.
   ///   - point: The value after a point's handlers, or nil when it has none.
   public func run(_ name: String, _ inputs: [String: Int], types: [Int]? = nil, roll: (Int) throws -> Int,
                   point: (String, Int) throws -> Int? = { _, _ in nil }) throws -> Run
   {
      guard let pipeline = pipelines[name] else
      {
         throw RulesetError("unknown pipeline \(JsonText.repr(name))")
      }

      var values: [String: Int] = [:]

      for input in pipeline.contract.inputs
      {
         values[input] = inputs[input] ?? RulesetLanguage.INPUT_DEFAULTS[input]
      }

      let runner = FormulaRunner(formulas: ruleset.named_formulas, battle: battle, type_factors: types)
      var trace: [Int] = []

      for bound in pipeline.steps
      {
         let variable = bound.step.variable

         switch bound.step.kind
         {
            case .point:
               let id = bound.step.point!

               if let changed = try point(id, values[variable] ?? 0)
               {
                  values[variable] = points[id]!.range.clamp(changed)
               }

            case .roll:
               let span = try runner.run(bound.step.tree!, values, constants)
               values[variable] = span <= 0 ? 0 : try roll(span)

            case .assign:
               let value = try runner.run(bound.step.tree!, values, constants)
               values[variable] = bound.range?.clamp(value) ?? value
         }

         trace.append(values[variable] ?? 0)
      }

      let outputs = OrderedMap(pipeline.contract.outputs.keys.map { ($0, values[$0] ?? 0) })
      return Run(outputs: outputs, variables: values, trace: trace)
   }

   /// A roll that is always the same number, moved below each span.
   public static func fixed_roll(_ value: Int) -> (Int) -> Int
   {
      return { span in max(0, min(span - 1, value)) }
   }
}
