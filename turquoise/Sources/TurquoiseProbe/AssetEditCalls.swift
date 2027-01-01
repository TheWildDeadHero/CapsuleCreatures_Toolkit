@testable import TurquoiseCore

/// Changes of an asset manifest, made one after another.
enum AssetEditCalls
{
   /// The engine's folder and page of the manifest asked last; reading them anew for every request takes too long.
   private static var kept: (path: String, engine: String, page: CodePage)?

   /// Makes the steps of a request.
   /// - Returns: for each step what it gave or its refusal, the manifest after it, and the unsaved images.
   static func run(_ request: JsonObject) throws -> Json
   {
      let path = request.text("path") ?? ""

      if kept?.path != path
      {
         let engine = try EngineFolder.find(for: path)
         kept = (path, engine, try AssetProject.game_page(for: path, engine: engine))
      }

      guard let kept else
      {
         return .null
      }

      let document = try Document.open(path, schema: AssetCompiler.SCHEMA)
      let project = AssetProject(document, engine: kept.engine, page: kept.page)
      let shown = [SpriteCalls.shown, TextCalls.shown, TextBoxCalls.shown, ScreenCalls.shown, DoorCalls.shown]
      let edits = [SpriteCalls.edit, TextCalls.edit, TextBoxCalls.edit, ScreenCalls.edit, DoorCalls.edit]
      return steps(request, document, shown: shown.map { part in { try part($0, $1, project) } },
                   edits: edits.map { part in { try part($0, $1, project) } })
   }

   /// Something a part of the steps does: it gets a step's name and values, and gives nil when it doesn't know it.
   typealias Part = (String, JsonObject) throws -> Json?

   /// Makes a request's steps in a document.
   static func steps(_ request: JsonObject, _ document: Document, shown: [Part], edits: [Part]) -> Json
   {
      return .array(JsonArray(request.objects("steps").map { step in
         let given: Json

         do
         {
            given = try answer(step, document, shown, edits)
         }
         catch
         {
            given = ["error": .string(words(for: error))]
         }

         let images = document.pending_images.map { ($0.key, digest($0.value)) }
         return [given, .string(JsonText.format_flat(.object(document.data))), .object(JsonObject(images))]
      }))
   }

   private static func answer(_ step: JsonObject, _ document: Document, _ shown: [Part], _ edits: [Part]) throws -> Json
   {
      let name = step.text("do") ?? ""

      if name == "save"
      {
         try document.save()
         return .null
      }

      for part in shown
      {
         if let found = try part(name, step)
         {
            return found
         }
      }

      var given: Json?

      try document.edit("change")
      {
         for part in edits where given == nil
         {
            given = try part(name, step)
         }
      }

      guard let given else
      {
         throw DocumentError("unknown step \(name)")
      }

      return given
   }

   static func digest(_ image: PixelImage) -> Json
   {
      return [.int(image.w), .int(image.h), AssetCalls.digest(image.rgba.map(Int.init))]
   }
}
