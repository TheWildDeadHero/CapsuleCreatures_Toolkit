using Jade.Core.Json;
using Jade.Core.Projects;

namespace Jade.Core.Battles.Previews;

/// <summary>The sprites of the game that presenters can have.</summary>
internal static class PresenterSprites
{
   private static readonly (int w, int h)[] sizes =
   [
      (8, 8), (8, 16), (16, 8), (8, 32), (16, 16), (32, 8), (16, 32), (32, 16), (32, 32), (32, 64), (64, 32), (64, 64),
   ];

   /// <summary>The sprites by their keys, with the size each takes on the screen.</summary>
   public static Dictionary<string, (int w, int h)> of(BattleProject project)
   {
      Dictionary<string, (int w, int h)> found = [];

      foreach (JsonObject asset in assets(project).objects("assets").Where(one => one.text("kind") == "sprite"))
      {
         if (asset.text("key") is string key && asset.get("width") is long w && asset.get("height") is long h)
         {
            found[key] = sizes.FirstOrDefault(size => size.w >= w && size.h >= h, sizes[^1]);
         }
      }

      return found;
   }

   private static JsonObject assets(BattleProject project)
   {
      try
      {
         return project.game_file("assets") is string path && File.Exists(path) ? JsonText.load(path) : [];
      }
      catch (Exception error) when (error is IOException or UnauthorizedAccessException or
                                    System.Text.Json.JsonException)
      {
         return [];
      }
   }
}
