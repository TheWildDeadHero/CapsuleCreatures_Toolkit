import Foundation
@testable import TurquoiseCore

/// The project part, for the comparison with the Python editor: what is asked is named by "do".
enum ProjectCalls
{
   static let SCHEMA = "capsule.project/1"

   static func answer(_ request: JsonObject) throws -> Json
   {
      switch request.text("do")
      {
         case "settings":
            return try SettingsCalls.settings(request)

         case "memory":
            return try SettingsCalls.memory(request)

         case "usage":
            return try SettingsCalls.usage(request)

         case "field":
            return try FieldCalls.profile(request)

         case "code page":
            return try FieldCalls.code_page(request)

         case "build":
            return try BuildCalls.plan(request)

         case "template":
            return try NewGameCalls.template(request)

         case "new game":
            return try NewGameCalls.new_game(request)

         case "sample":
            return try NewGameCalls.sample(request)

         case "leaving":
            return NewGameCalls.leaving(request)

         case "create world":
            return try NewGameCalls.create_world(request)

         case "add world":
            return try NewGameCalls.add_world(request)

         case "import":
            return try NewGameCalls.import_world(request)

         case "save shapes":
            return try SaveCalls.shapes(request)

         case "game block":
            return try SaveCalls.block(request)

         case "upgrade":
            return try SaveCalls.upgrade(request)

         case "versions", "plugin list", "plugin game", "plugin fields", "plugin data", "plugin program",
               "plugin command":
            return try PluginCalls.answer(request)

         case let name:
            throw DocumentError("unknown project call \(name ?? "")")
      }
   }

   /// A list of values as JSON.
   static func list<Item>(_ items: [Item], _ value: (Item) -> Json) -> Json { .array(JsonArray(items.map(value))) }

   /// Runs steps and collects their refusals.
   static func refusals(_ steps: [Json], _ run: (JsonArray) throws -> Void) -> Json
   {
      return .strings(steps.compactMap { step in
         do
         {
            try run(step.array ?? JsonArray([]))
            return nil
         }
         catch
         {
            return words(for: error)
         }
      })
   }
}
