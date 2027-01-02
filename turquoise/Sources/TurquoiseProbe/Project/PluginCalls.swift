import Foundation
@testable import TurquoiseCore

/// Plugins: their manifests, the fields they declare, and the data they keep on a game's records.
enum PluginCalls
{
   static func answer(_ request: JsonObject) throws -> Json
   {
      switch request.text("do")
      {
         case "versions":
            return try versions(request)

         case "plugin list":
            return try list(request)

         case "plugin game":
            return game(request)

         case "plugin fields":
            return fields(request)

         case "plugin data":
            return try data(request)

         case "plugin program":
            return try program(request)

         default:
            return try .strings(PluginCommand(request.child("command") ?? JsonObject()).words(
               (request.child("values")?.entries).map
               {
                  Dictionary(uniqueKeysWithValues: $0.map { ($0, $1.text ?? "") })
               }
                  ?? [:], project: "P"))
      }
   }

   private static func versions(_ request: JsonObject) throws -> Json
   {
      let version = try CalendarVersion(request["version"])
      return [.bool(try version.satisfies(request.text("wanted") ?? "")), .string(version.removable_from)]
   }

   private static func list(_ request: JsonObject) throws -> Json
   {
      let toolkit = ToolkitFolder.find() ?? ""
      var checks = PluginChecks(studio: PluginChecks.version(of: toolkit))
      try Files.folders(in: Files.join(toolkit, "capsule_studio/extensions")).filter {
         Files.exists(Files.join($0, PluginManifest.FILE))
      }.forEach { try checks.add($0, is_own: true) }
      let own = checks.plugins.count
      let refusals = (request.array("folders")?.texts ?? []).compactMap { folder -> String? in
         do
         {
            try checks.add(folder)
            return nil
         }
         catch
         {
            return words(for: error)
         }
      }
      return [.strings(refusals), ProjectCalls.list(Array(checks.plugins.dropFirst(own))) { plugin in
         [.string(plugin.id), .string(plugin.title), .string(plugin.version), .int(plugin.api),
          .string(plugin.command_group), .strings(plugin.wheels), .optional(plugin.requires_studio),
          .strings(plugin.requires_plugins), .optional(plugin.extension_module), .optional(plugin.connector),
          .string(plugin.folder)]
      }]
   }

   private static func game(_ request: JsonObject) -> Json
   {
      return ProjectCalls.list(request.array("paths")?.texts ?? []) { path in
         let found = PluginFolders.game(of: path)
         let listed = found.map { found in
            Compiled { try PluginFolders.listed(JsonText.load(found), at: found) }
         }
         return [.optional(found), .optional(PluginFolders.game(of_world: path)),
                 .strings(listed?.value ?? []), .optional(listed?.error)]
      }
   }

   private static func fields(_ request: JsonObject) -> Json
   {
      let field = ConnectorField(request.child("field") ?? JsonObject())
      return [.object(field.new_block()),
              ProjectCalls.list(request.array("kinds")?.texts ?? []) { kind in
                 ProjectCalls.list(field.references(to: kind)) { .strings($0) }
              },
              ProjectCalls.list(request.array("blocks")?.items ?? []) { block in
                 [.strings(field.check(block, "here")), block.object.map { .object(field.complete($0)) } ?? block]
              }]
   }

   private static func connectors(_ request: JsonObject) -> [PluginRegistry.Connector]
   {
      return PluginRegistry(JsonObject([("connectors", request["connectors"])])).connectors
   }

   private static func change(_ item: Json) throws -> PluginData.Change
   {
      let parts = item.array?.items ?? []
      return (try AttachPoint.named(parts[0].text ?? ""), parts[1].text ?? "", parts[2])
   }

   private static func data(_ request: JsonObject) throws -> Json
   {
      let store = PluginFiles()
      let data = PluginData(request.text("project") ?? "", connectors(request), store)
      var answers: [Json] = []
      let refusals = ProjectCalls.refusals(request.array("steps")?.items ?? []) { step in
         let parts = step.items
         let plugin = parts[1].text ?? ""

         switch parts[0].text
         {
            case "targets":
               let targets = try data.targets(AttachPoint.named(plugin))
               answers.append(ProjectCalls.list(targets) { [.string($0.name), .string($0.path)] })

            case "records":
               answers.append(.strings(try data.records(plugin, AttachPoint.named(parts[2].text ?? ""))))

            case "get":
               answers.append(try data.get(plugin, AttachPoint.named(parts[2].text ?? ""), parts[3].text ?? ""))

            case "set":
               let label = try data.set(plugin, AttachPoint.named(parts[2].text ?? ""), parts[3].text ?? "",
                                        parts[4]).undo_label
               answers.append(.optional(label))

            case "apply":
               answers.append(.int(try data.apply(plugin, (parts[2].array?.items ?? []).map(change), "Import").count))

            default:
               answers.append(.strings(try data.follow_rename(plugin, parts[2].text ?? "", to: parts[3].text,
                                                              "Rename")))
         }
      }
      try store.changed.forEach { try $0.save() }
      return [refusals, .array(JsonArray(answers))]
   }

   /// Asks the program the plugins run in.
   private static func program(_ request: JsonObject) throws -> Json
   {
      let manifest = request.text("project") ?? ""
      let folders = try PluginFolders.listed(JsonText.load(manifest), at: manifest)
      let host = try PluginProcess(manifest, folders, toolkit: ToolkitFolder.find() ?? "",
                                   engine: request.text("engine"))
      return ProjectCalls.list(request.array("questions")?.items ?? []) { question in
         Compiled { try host.ask(question.object ?? JsonObject()) }.value ?? "refused"
      }
   }
}
