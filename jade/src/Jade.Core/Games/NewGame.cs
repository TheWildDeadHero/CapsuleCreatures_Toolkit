using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Projects;

namespace Jade.Core.Games;

/// <summary>Makes new games.</summary>
internal static class NewGame
{
   private const string DATA_FOLDER = "data";

   /// <summary>Makes a game in a new folder: battle data of a template, a first scene and a world.</summary>
   /// <param name="folder">The folder; it does not exist or is empty.</param>
   /// <param name="template">The template.</param>
   /// <param name="name">The game's name, or null for the folder's.</param>
   /// <param name="with_world">Whether it gets the scene and the world, so it builds and runs at once.</param>
   /// <returns>The project manifest's path.</returns>
   public static string create(string folder, GameTemplate template, string? name = null, bool with_world = true)
   {
      folder = Path.GetFullPath(folder);

      if (!is_free(folder))
      {
         throw new DocumentError($"{folder} is not an empty folder: a new game starts in a new folder");
      }

      List<string> written = GameTemplates.apply(template, Path.Combine(folder, DATA_FOLDER));
      string shown = name ?? Path.GetFileName(folder);
      JsonObject project = new()
      {
         ["schema"] = ProjectManifest.SCHEMA,
         ["name"] = GameNames.build(shown),
         ["editor"] = new JsonObject { ["template"] = GameTemplates.noted(template) },
      };

      foreach ((string key, string path) in GameTemplates.game_manifests(written))
      {
         project[key] = PathText.relative(path, folder);
      }

      if (with_world)
      {
         StarterScene.add(folder, project, shown);
      }

      string file = Path.Combine(folder, GameProject.REFERENCE_FOLDER, GameProject.FILE);
      JsonText.save(file, project);

      if (with_world)
      {
         GameWorlds.create(ProjectManifest.open(file), true);
      }

      return file;
   }

   /// <summary>Whether a new game may go into a folder: it does not exist or is empty.</summary>
   public static bool is_free(string folder)
   {
      return !File.Exists(folder) && (!Directory.Exists(folder) || !Directory.EnumerateFileSystemEntries(folder).Any());
   }
}
