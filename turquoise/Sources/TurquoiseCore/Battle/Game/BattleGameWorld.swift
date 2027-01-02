/// The world of the battle data's game: what field actions can be used on.
struct BattleGameWorld
{
   private static let MAPS_KEY = "maps"

   let world: ScriptWorld

   /// Reads the world of a battle's game; nil when it has none, or one the map compiler refuses.
   init?(_ project: BattleProject)
   {
      guard let game = ProjectManifest.find(for: project.battle.path), let data = try? JsonText.load(game),
            let path = try? ProjectManifest.files(data, at: game)[BattleGameWorld.MAPS_KEY], Files.exists(path),
            let manifest = try? JsonText.load(path),
            let world = try? ScriptWorld(manifest, { map in
               try? .object(JsonText.load(Files.join(Files.folder(of: path), map)))
            }) else
      {
         return nil
      }

      self.world = world
   }
}
