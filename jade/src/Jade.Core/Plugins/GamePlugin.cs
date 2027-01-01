using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;

namespace Jade.Core.Plugins;

/// <summary>A plugin a game lists.</summary>
/// <param name="folder">Its folder.</param>
/// <param name="manifest">Its manifest, or null when it cannot be read.</param>
/// <param name="problem">Why it is not used, or null.</param>
internal sealed record GamePlugin(string folder, PluginManifest? manifest, string? problem)
{
   private const long OLDEST_API = 1;
   private const long API = 3;
   private const long CONNECTOR_API = 3;

   /// <summary>The plugins a game lists, in their order.</summary>
   /// <param name="project">The game's project manifest.</param>
   /// <exception cref="DocumentError">The list is damaged.</exception>
   public static List<GamePlugin> all(Document project)
   {
      List<GamePlugin> found = [];

      foreach (string folder in folders(project))
      {
         try
         {
            PluginManifest manifest = PluginManifest.read(folder);
            found.Add(new GamePlugin(folder, manifest, problem_of(manifest, found)));
         }
         catch (DocumentError e)
         {
            found.Add(new GamePlugin(folder, null, e.Message));
         }
      }

      return found;
   }

   /// <summary>The folders of the plugins a game lists.</summary>
   /// <exception cref="DocumentError">The list is damaged.</exception>
   public static List<string> folders(Document project)
   {
      string game = ProjectManifest.game_folder(project);
      return project.data.get("plugins", new JsonArray()) is JsonArray list && list.All(entry => entry is string)
         ? list.Select(entry => PathText.real(Path.Combine(game, (string)entry!))).ToList()
         : throw new DocumentError($"{project.path}: plugins lists plugin folders (relative to {game})");
   }

   /// <summary>Why a plugin cannot be used, or null. Its own code is checked by <see cref="PluginRequest"/>.</summary>
   private static string? problem_of(PluginManifest manifest, List<GamePlugin> before)
   {
      List<PluginManifest> loaded = before.Where(plugin => plugin.problem is null).Select(plugin => plugin.manifest!)
                                          .ToList();
      string id = manifest.id;

      if (loaded.FirstOrDefault(plugin => plugin.id == id) is { } twin)
      {
         return $"plugin {id}: loaded twice ({twin.folder} and {manifest.folder})";
      }

      if (manifest.api is < OLDEST_API or > API)
      {
         return $"plugin {id}: written for plugin API {manifest.api}; this studio has API {API} (it loads plugins " +
                $"written for API {OLDEST_API} to {API})";
      }

      if (manifest.studio is { Length: > 0 } needed && !CalendarVersion.satisfies(CalendarVersion.STUDIO, needed))
      {
         return $"plugin {id}: needs capsule-studio {needed}; this is {CalendarVersion.STUDIO}";
      }

      List<string> missing = manifest.plugins.Where(other => loaded.All(plugin => plugin.id != other)).ToList();

      if (missing.Count > 0)
      {
         return $"plugin {id}: needs plugin(s) {string.Join(", ", missing)} (list them first)";
      }

      return manifest.connector is not null && manifest.api < CONNECTOR_API
         ? $"plugin {id}: has a connector, which needs plugin API {CONNECTOR_API} (plugin.json \"api\" is " +
           $"{manifest.api})"
         : null;
   }
}
