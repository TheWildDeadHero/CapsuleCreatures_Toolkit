import Foundation
@testable import TurquoiseCore

/// What saves hold, and upgrades of older games.
enum SaveCalls
{
   static func shapes(_ request: JsonObject) throws -> Json
   {
      func read() throws -> SaveShapes { try SaveShapes(request.text("manifest") ?? "",
                                                        engine: request.text("engine") ?? "") }

      let before = try read()
      let rows = ProjectCalls.list(before.rows) { row in
         [.string(row.bank), .string(SaveShapes.shown(row.hash)), .int(row.bytes), .int(row.entries),
          .bool(row.is_recorded)]
      }
      let older = ProjectCalls.list(before.older) { shape in
         [.string(shape.bank), .string(SaveShapes.shown(shape.hash)), .int(shape.kept), .int(shape.dropped)]
      }
      return [rows, older, .int(try before.record()), .strings(try read().rows.filter { !$0.is_recorded }.map(\.bank))]
   }

   static func block(_ request: JsonObject) throws -> Json
   {
      let save = request.child("save") ?? JsonObject()
      let refusals = ProjectCalls.refusals(request.array("steps")?.items ?? []) { step in
         let values = step.items

         switch values[0].text
         {
            case "set":
               try GameBlock.set(save, version: values[1].integer ?? 0, size: values[2].integer ?? 0,
                                 (values[3].array?.integers ?? []).map { UInt8($0) })

            case "write":
               try GameBlock.write(save, (values[2].array?.integers ?? []).map { UInt8($0) },
                                   at: values[1].integer ?? 0)

            case "read":
               _ = try GameBlock.read(save, from: values[1].text ?? "")

            default:
               GameBlock.clear(save)
         }
      }
      let image = try request.text("image").map { try GameBlock.add(to: Files.read($0), save) }
      return [refusals, .object(save), .strings(GameBlock.problems(save)),
              GameBlock.summary(save).map(Json.string) ?? .null,
              .array(JsonArray((image ?? []).map { .int(Int($0)) })),
              ProjectCalls.list(try GameBlock.rows(save)) { [.int($0.offset), .string($0.bytes)] }]
   }

   static func upgrade(_ request: JsonObject) throws -> Json
   {
      let plan = try GameUpgrade.plan(Files.join(request.text("game") ?? "", NewGame.PROJECT),
                                      engine: request.text("engine") ?? "")
      let done = try request["apply"].flag == true && plan.refused.isEmpty ? plan.apply() : nil
      return [.int(plan.count), .strings(plan.lines), .strings(plan.notes), .strings(plan.refused),
              .string(plan.count > 0 ? plan.question : ""), .bool(done != nil)]
   }
}
