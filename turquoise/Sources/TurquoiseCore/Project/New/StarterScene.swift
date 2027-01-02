import Foundation

/// The scene every new game starts with, so it builds and runs at once: the player on the start map, who walks with the
/// D-pad, and a box with the game's name.
enum StarterScene
{
   private static let SOURCE_TEMPLATE = "game.cpp.in"
   private static let PLAYER_TEMPLATE = "player.json"
   private static let SOURCE = "src/game.cpp"
   private static let TITLE_MARK = "@GAME_TITLE@"
   private static let MARK = Pattern("@[A-Z_]+@")

   private static let ASSETS_SCHEMA = "capsule.assets/1"
   private static let ASSETS_FILE = "data/assets.json"
   private static let ASSETS = "assets"
   private static let NOTES = "The game's art. sprite:PLAYER is the player's sprite in the first scene " +
                              "(src/game.cpp): " +
                              "simple shapes, replace them."

   private static func source(_ name: String, _ sources: GameSources) throws -> String
   {
      let path = try sources.scene_file(SOURCE_TEMPLATE)
      let text = try Files.text(path).replacingOccurrences(of: TITLE_MARK, with: GameNames.title(name))

      if let left = MARK.first(in: text)
      {
         throw DocumentError("\(path): \(left.text(0)) is not a mark the Studio fills")
      }

      return text
   }

   private static func player(_ sources: GameSources) throws -> JsonObject
   {
      let path = try sources.scene_file(PLAYER_TEMPLATE)
      let data = try JsonText.load(path)

      guard data.text("key") != nil else
      {
         throw DocumentError("\(path): not an asset record")
      }

      return data
   }

   /// Puts the player's sprite into the game's asset manifest, a new one when it names none.
   private static func add_player(_ game: String, _ project: JsonObject, _ name: String, _ sources: GameSources) throws
   {
      let player = try player(sources)
      let path: String
      let data: JsonObject

      if let relative = project.text(ASSETS), !relative.isEmpty
      {
         path = Files.join(game, relative)
         data = try JsonText.load(path)

         guard data.text("schema") == ASSETS_SCHEMA else
         {
            throw DocumentError("\(path): not an asset manifest (\(ASSETS_SCHEMA))")
         }
      }
      else
      {
         path = Files.join(game, ASSETS_FILE)

         guard !Files.exists(path) else
         {
            throw DocumentError("\(path) exists already: a new game starts in a new folder")
         }

         data = JsonObject([("schema", .string(ASSETS_SCHEMA)), ("id", .string(name + "_assets")),
                            ("editor", ["notes": .string(NOTES)]), (ASSETS, [])])
         project.insert([(ASSETS, .string(ASSETS_FILE))], before: { $0 == "battle" })
      }

      guard !data.objects(ASSETS).contains(where: { $0["key"] == player["key"] }) else
      {
         throw DocumentError("\(path) has an asset \(JsonText.repr(player["key"])) already")
      }

      data.array_or_new(ASSETS).append(.object(player))
      try JsonText.save(path, .object(data))
   }

   /// Gives a new game its first scene, and its project manifest what the build needs for it.
   /// - Parameter project: the manifest's data; the caller saves it.
   static func add(to game: String, _ project: JsonObject, name: String, _ sources: GameSources) throws
   {
      let path = Files.join(game, SOURCE)

      guard !Files.exists(path) else
      {
         throw DocumentError("\(path) exists already: a new game starts in a new folder")
      }

      let text = try source(name, sources)
      try add_player(game, project, GameNames.build(name), sources)
      try Files.write(path, Array(text.utf8))

      project.remove("rom")
      project.remove("sources")
      project.insert([("rom", ["title": .string(GameNames.rom_title(name)), "code": .string(GameNames.ROM_CODE),
                               "maker": .string(GameNames.ROM_MAKER)]),
                      ("sources", [.string(SOURCE)])], after: GameTemplate.EDITOR)
   }
}
