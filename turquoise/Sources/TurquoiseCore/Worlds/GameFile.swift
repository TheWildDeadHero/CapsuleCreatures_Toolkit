/// Finds the world a game names in its project manifest.
public enum GameFile
{
   /// Project manifest schema.
   public static let PROJECT_SCHEMA = "capsule.project/1"

   /// Key of the project manifest that names the world, relative to the game folder.
   private static let WORLD_KEY = "maps"

   /// The world file to open for a file the user picked: a world.json itself, or the one a game's
   /// reference/project.json names.
   public static func world_path(_ path: String) throws -> String
   {
      let full = Files.full_path(path)
      let data = try JsonText.load(full)

      if data.text("schema") == MapFormat.WORLD_SCHEMA
      {
         return full
      }

      guard data.text("schema") == PROJECT_SCHEMA else
      {
         throw DocumentError("\(Files.name(of: full)) is neither a game (project.json) nor a world (world.json)")
      }

      guard let relative = data.text(WORLD_KEY), !relative.isEmpty else
      {
         throw DocumentError("this game has no world yet")
      }

      // Paths in the manifest count from the game folder, the one reference/ is in.
      return Files.join(Files.folder(of: Files.folder(of: full)), relative)
   }
}
