/// The pipelines' steps with what they can reach, and their results for given inputs.
public enum PipelineTrace
{
   private static let SPEED_STAGE = "speed_stage_id"

   /// A step with what it can reach.
   public struct Row
   {
      public let index: Int
      public let kind: String
      public let variable: String
      public let text: String

      /// What its variable holds after it, before its limits, and the limits.
      public let bounds: ValueRange
      public let analysed: ValueRange?
      public let range: ValueRange?
      public let clamp_active: Bool
   }

   /// A step that ran, with the value it found (a point's) and left.
   public struct Step
   {
      public let index: Int
      public let kind: String
      public let variable: String
      public let before: Int?
      public let value: Int
      public let text: String
   }

   private static func text(_ step: Ruleset.Step) -> String
   {
      switch step.kind
      {
         case .point:
            return "point \(step.point ?? "") on \(step.variable)"

         case .roll:
            return "roll \(step.variable) in [0, \(step.expression))"

         case .assign:
            return "let \(step.variable) = \(step.expression)"
      }
   }

   private static func kind(_ step: Ruleset.Step) -> String
   {
      return step.kind == .assign ? "let" : step.kind == .point ? "point" : "roll"
   }

   /// The checked pipelines: against this battle when it compiles, else against neutral numbers.
   private static func bound(_ project: BattleProject) -> (pipelines: BoundRuleset?, is_own: Bool, problem: String?)
   {
      do
      {
         return (try project.compiled().pipelines, true, nil)
      }
      catch
      {
         let problem = words(for: error)
         let name = Files.name(of: project.ruleset.path)

         do
         {
            let ruleset = try Ruleset(.object(Manifests.strip(project.ruleset.data)), name)
            return (try BoundRuleset(ruleset, nil, name), false, problem)
         }
         catch
         {
            return (nil, false, words(for: error))
         }
      }
   }

   /// A pipeline's steps with what they can reach.
   /// - Returns: The rows, why the data does not compile, and whether the numbers are this battle's.
   public static func report(_ project: BattleProject,
                             _ name: String) throws -> (rows: [Row], problem: String?, is_own: Bool)
   {
      _ = try PipelineEdits.inputs(name)
      let (bound, is_own, problem) = bound(project)
      let steps = bound?.pipelines[name]?.steps ?? []

      return (steps.enumerated().map { index, step in
         Row(index: index, kind: kind(step.step), variable: step.step.variable, text: text(step.step),
             bounds: step.bounds, analysed: step.analysed, range: step.range, clamp_active: step.clamp_active)
      }, problem, is_own)
   }

   static func steps(_ pipeline: BoundRuleset.Pipeline?, _ run: BoundRuleset.Run,
                     before: [Int?] = []) -> [Step]
   {
      var points = before.makeIterator()

      return zip(pipeline?.steps ?? [], run.trace).enumerated().map { index, pair in
         let (bound, value) = pair
         let before = bound.step.kind == .point ? points.next() ?? nil : nil
         return Step(index: index, kind: kind(bound.step), variable: bound.step.variable, before: before, value: value,
                     text: text(bound.step))
      }
   }

   /// Runs a pipeline on given inputs; the points leave their values.
   /// - Parameter roll: The number every roll draws, moved below its span.
   public static func run(_ project: BattleProject, _ name: String, _ given: [String: Int],
                          roll: Int = 0) throws -> (outputs: OrderedMap<String, Int>, trace: [Step])
   {
      let inputs = try PipelineEdits.inputs(name)
      let missing = inputs.filter { given[$0] == nil && RulesetLanguage.INPUT_DEFAULTS[$0] == nil }

      guard missing.isEmpty else
      {
         throw DocumentError("\(name) needs \(BattleChecks.listed(missing))")
      }

      let (bound, _, problem) = bound(project)

      guard let bound else
      {
         throw DocumentError(problem ?? "")
      }

      var values = given

      if inputs.contains(SPEED_STAGE), values[SPEED_STAGE] == nil,
         let order = try? project.compiled().stats.first(where: \.order), order.stage != BattleChecks.NONE8
      {
         values[SPEED_STAGE] = order.stage
      }

      do
      {
         let run = try bound.run(name, values, roll: BoundRuleset.fixed_roll(roll))
         return (run.outputs, steps(bound.pipelines[name], run))
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }
}
