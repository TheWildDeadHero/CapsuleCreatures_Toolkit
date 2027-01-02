@testable import TurquoiseCore

/// The battle compiler's answers for tests/parity/compare_battle.py.
enum BattleCompilerCalls
{
   /// The page of the engine asked last.
   private static var page: (path: String, page: CodePage)?

   static func code_page(_ path: String) throws -> CodePage
   {
      if let page, page.path == path
      {
         return page.page
      }

      let read = try CodePage(JsonText.load(path), Files.name(of: path))
      page = (path, read)
      return read
   }

   /// Compiles the manifest at "path", with "documents" (JSON or effect code by path) in place of the files.
   static func compile(_ request: JsonObject) throws -> Json
   {
      var inputs = CompiledBattle.Inputs(page: try code_page(request.text("page") ?? ""))
      let documents = request.child("documents").map { Array($0.entries) } ?? []
      inputs.sources = ManifestSources(Dictionary(uniqueKeysWithValues: documents))
      let battle = try CompiledBattle(request.text("path") ?? "", inputs)
      return dump(battle)
   }

   private static func dump(_ battle: CompiledBattle) -> Json
   {
      let made = JsonObject()

      for case let (name?, value) in Mirror(reflecting: battle).children where name != "battle"
      {
         made[name] = ValueDump.json(value)
      }

      return .object(made)
   }
}
