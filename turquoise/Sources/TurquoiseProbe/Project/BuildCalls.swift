import Foundation
@testable import TurquoiseCore

/// How a game is built.
enum BuildCalls
{
   private static let IS_PROGRAM: [FileAttributeKey: Any] = [.posixPermissions: 0o755]

   private static func step(_ step: BuildPlan.Step?) -> Json
   {
      guard let step else
      {
         return .null
      }

      return [.string(step.title), .strings(step.command), .string(step.shown), .string(step.folder),
              .object(JsonObject(step.environment.sorted { $0.key < $1.key }.map { ($0.key, .string($0.value)) }))]
   }

   static func plan(_ request: JsonObject) throws -> Json
   {
      let variables = request.child("environment") ?? JsonObject()
      let environment = Dictionary(uniqueKeysWithValues: variables.entries.map { ($0, $1.text ?? "") })

      for file in Files.entries(in: environment["PATH"] ?? "")
      {
         try FileManager.default.setAttributes(IS_PROGRAM, ofItemAtPath: file)
      }

      let host = BuildHost(environment: environment, cores: request.integer("cores") ?? 1)
      let plan = try BuildPlan.make(request.text("path") ?? "", for: .named(request.text("target") ?? ""),
                                    is_debug: request["debug"].flag == true, is_run: request["run"].flag == true,
                                    engine: request.text("engine") ?? "", host: host)
      return [.string(plan.target.id), .string(plan.preset), .string(plan.name), .string(plan.out),
              ProjectCalls.list(plan.steps, step), .strings(plan.problems), step(plan.run),
              .string(plan.run_problem ?? ""), .string(plan.output ?? "")]
   }
}
