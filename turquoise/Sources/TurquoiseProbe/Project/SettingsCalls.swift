import Foundation
@testable import TurquoiseCore

/// Build settings, GBA memory and what a build uses.
enum SettingsCalls
{
   private static func open(_ request: JsonObject) throws -> Document
   {
      return try Document.open(request.text("path") ?? "", schema: ProjectCalls.SCHEMA)
   }

   static func settings(_ request: JsonObject) throws -> Json
   {
      let project = try open(request)
      let refused = ProjectCalls.refusals(request.get("steps", missing: []).array?.items ?? [])
      { step in
         let (key, value) = (step.items[1].text ?? "", step.items[2])

         switch step.items[0].text
         {
            case "set":
               try BuildSettingEdits.set(project, key, value)

            case "clear":
               try BuildSettingEdits.clear(project, key)

            case "undo":
               project.undo()

            default:
               try BuildSettingEdits.set_waits(project, [(key, value)])
         }
      }

      let rows: Json

      do
      {
         rows = ProjectCalls.list(try BuildSettingEdits.rows(project)) {
            [.string($0.setting.key), .int($0.value), .bool($0.is_given), .optional($0.error), .string($0.shown)]
         }
      }
      catch
      {
         rows = [.string(words(for: error))]
      }

      try project.save()
      return [refused, rows, ProjectCalls.list(BuildSettingEdits.problems(project)) {
         [.bool($0.is_error), .string($0.text)]
      }]
   }

   private static func shown(_ report: MemoryReport) -> Json
   {
      return [.string(report.line), .bool(report.fits), .strings(report.problems), .string(report.arena_share(9000))]
   }

   static func memory(_ request: JsonObject) throws -> Json
   {
      let engine = request.text("engine")

      if let log = request.text("log")
      {
         let found = MemoryReports.parse(log)
         return [ProjectCalls.list(found.reports, shown), .strings(found.failures)]
      }

      if let symbols = request.text("symbols")
      {
         return shown(try MemoryReports.report(symbols: symbols, "game.elf", reserve: request.integer("reserve") ?? 0,
                                               engine: engine))
      }

      if let start = request.text("near")
      {
         return .strings(BuildFolder.near(start, engine: engine))
      }

      let folder = BuildFolder(request.text("path") ?? "", engine: engine)
      let refused = ProjectCalls.refusals(request.get("steps", missing: []).array?.items ?? [])
      {
         try folder.set($0.items[0].text ?? "", $0.items[1].text ?? "")
      }
      let settings = try folder.settings()
      return [refused, [.bool(settings.is_gba), .bool(settings.has_checks), .int(settings.reserve),
                        .optional(settings.arena)], .strings(MemoryReports.programs(folder.path))]
   }

   static func usage(_ request: JsonObject) throws -> Json
   {
      let project = try open(request)
      let engine = request.text("engine") ?? ""
      let usage = try BuildUsage(request.text("build") ?? "", BuildUsage.game(project), engine: engine)
      var manifest = try Exclusion.read(project)
      var saved: Json = .null

      if let chosen = request.child("chosen")
      {
         let lists = Dictionary(uniqueKeysWithValues: chosen.keys.map { ($0, chosen.texts($0)) })
         manifest = try Exclusion.make(usage, lists, old: manifest)
         let written = try manifest?.save(project)
         saved = [.optional(written?.path), .bool(written?.is_added ?? false)]
         try project.save()
      }

      return [saved, ProjectCalls.list(usage.modules(manifest)) {
         [.string($0.name), .strings($0.users), .bool($0.is_optional), .bool($0.is_suggested), .bool($0.is_called),
          .bool($0.is_excluded), .optional($0.bytes)]
      }, ProjectCalls.list(try usage.script_ops(manifest) + usage.effect_parts(manifest)) {
         [.string($0.list), .string($0.name), .int($0.uses), .bool($0.is_suggested), .bool($0.is_excluded),
          .bool($0.is_core)]
      }, ProjectCalls.list(BuildUsage.PartState.allCases) { state in
         .strings(usage.effect_parts(manifest).filter { $0.has(state) }.map(\.name))
      }, ProjectCalls.list(usage.remarks) { [.string($0.level.rawValue), .string($0.text)] }]
   }
}
