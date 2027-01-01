using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>Finds the world a game names in its project manifest.</summary>
public static class GameFile
{
   /// <summary>Project manifest schema.</summary>
   public const string PROJECT_SCHEMA = "capsule.project/1";

   /// <summary>Key of the project manifest that names the world, relative to the game folder.</summary>
   private const string WORLD_KEY = "maps";

   /// <summary>Whether a file is a world.</summary>
   public static bool is_world(string path) => JsonText.load(path).text("schema") == MapFormat.WORLD_SCHEMA;

   /// <summary>The world file to open for a file the user picked: a world itself, or the one a game names.</summary>
   /// <param name="path">A world.json, or a game's reference/project.json.</param>
   public static string world_path(string path)
   {
      string full = Path.GetFullPath(path);
      JsonObject data = JsonText.load(full);

      if (data.text("schema") == MapFormat.WORLD_SCHEMA)
      {
         return full;
      }

      if (data.text("schema") != PROJECT_SCHEMA)
      {
         throw new DocumentError($"{Path.GetFileName(full)} is neither a game (project.json) nor a world (world.json)");
      }

      if (data.text(WORLD_KEY) is not { Length: > 0 } relative)
      {
         throw new DocumentError("this game has no world yet");
      }

      // Paths in the manifest count from the game folder, the one reference/ is in.
      string game_folder = Path.GetDirectoryName(Path.GetDirectoryName(full)!) ??
                           throw new DocumentError("a project manifest belongs in the game's reference folder");
      return Path.GetFullPath(Path.Combine(game_folder, relative));
   }
}
