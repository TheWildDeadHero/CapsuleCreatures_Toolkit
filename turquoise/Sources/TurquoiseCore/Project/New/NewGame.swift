/// Makes a new game's folder from a template: its data, a world, a first scene and the project manifest.
enum NewGame
{
   static let PROJECT = "reference/project.json"
   static let BATTLE_FILE = "battle.json"
   private static let DATA = "data"

   /// The keys of the project manifest for the manifests a template has.
   private static let KEYS = ["capsule.battle/1": "battle", "capsule.assets/1": "assets"]

   static func is_free(_ folder: String) -> Bool
   {
      return !Files.exists(folder) || (Files.is_folder(folder) && Files.entries(in: folder).isEmpty)
   }

   /// The copied manifests a project manifest names, with their keys.
   private static func manifests(_ written: [String]) -> [(key: String, path: String)]
   {
      var found: [(key: String, path: String)] = []

      for path in written where path.hasSuffix(".json")
      {
         let schema = (try? JsonText.load(path))?.text("schema")

         if let key = schema.flatMap({ KEYS[$0] }), !found.contains(where: { $0.key == key })
         {
            found.append((key, path))
         }
      }

      return found
   }

   /// The battle manifest among copied files, or nil.
   static func battle_manifest(_ written: [String]) -> String?
   {
      return manifests(written).first { $0.key == "battle" }?.path
   }

   /// Makes a game.
   /// - Parameter name: its name; nil: the folder's.
   /// - Returns: its project manifest.
   static func make(_ folder: String, _ template: GameTemplate, name: String?, _ sources: GameSources) throws -> String
   {
      guard is_free(folder) else
      {
         throw DocumentError("\(folder) is not an empty folder: a new game starts in a new folder")
      }

      guard let engine = sources.engine else
      {
         throw DocumentError("The engine was not found, so there is nothing to build the game with.")
      }

      let shown = name.flatMap { $0.isEmpty ? nil : $0 } ?? Files.name(of: folder)
      let written = try template.apply(to: Files.join(folder, DATA))
      let data = JsonObject([("schema", .string(GameFile.PROJECT_SCHEMA)), ("name", .string(GameNames.build(shown))),
                             (GameTemplate.EDITOR, .object(JsonObject([(GameTemplate.RECORD, template.record)])))])

      for (key, path) in manifests(written)
      {
         data[key] = .string(Files.relative(path, to: folder))
      }

      let project = Files.join(folder, PROJECT)
      try StarterScene.add(to: folder, data, name: shown, sources)
      try JsonText.save(project, .object(data))
      let document = try Document.open(project, schema: GameFile.PROJECT_SCHEMA)
      _ = try GameWorld(document).create(engine: engine, is_starter: true)
      return project
   }
}
