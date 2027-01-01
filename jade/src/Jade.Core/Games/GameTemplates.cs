using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Games;

/// <summary>A template of a plugin.</summary>
/// <param name="plugin">The plugin's id.</param>
/// <param name="path">The template's folder or manifest.</param>
internal sealed record PluginTemplate(string plugin, string path);

/// <summary>Finds the templates of battle data and copies them.</summary>
internal static class GameTemplates
{
   /// <summary>The environment variable that names the reference repository's folder of rules.</summary>
   public const string REFERENCE_VARIABLE = "CAPSULE_REFERENCE";

   private const string BLANK = "blank";
   private const string SAMPLES = "samples";
   private const string TEMPLATES = "templates";
   private const string JSON = ".json";

   /// <summary>The reference repository beside the engine: a copy to work on first, then the plain one.</summary>
   private static readonly IReadOnlyList<string> reference_folders =
      ["CapsuleCreatures_PocketProject-work/rules", "CapsuleCreatures_PocketProject/rules"];

   /// <summary>The project manifest's key for each kind of manifest a template copies.</summary>
   private static readonly Dictionary<string, string> game_keys = new()
   {
      ["capsule.battle/1"] = "battle", ["capsule.assets/1"] = "assets",
   };

   /// <summary>All templates: the program's own, the engine's, the reference repository's and those of plugins.
   /// </summary>
   /// <param name="of_plugins">The templates of the game's plugins.</param>
   /// <returns>The templates, and what is wrong with those left out.</returns>
   public static (List<GameTemplate> found, List<string> problems) discover(
      IReadOnlyList<PluginTemplate>? of_plugins = null)
   {
      List<GameTemplate> found = [];
      List<string> problems = [];

      void add(Func<GameTemplate> load, string prefix = "")
      {
         try
         {
            GameTemplate template = load();

            if (found.FirstOrDefault(other => other.id == template.id) is GameTemplate first)
            {
               problems.Add($"template {JsonText.repr(template.id)} of {template.folder} is left out: " +
                            $"{first.label} has that id");
               return;
            }

            found.Add(template);
         }
         catch (DocumentError e)
         {
            problems.Add(prefix + e.Message);
         }
      }

      void add_folder(string folder, TemplateOrigin origin)
      {
         foreach (string manifest in manifests_in(folder, GameTemplate.FILE))
         {
            add(() => GameTemplate.load(manifest, origin));
         }
      }

      add(() => GameTemplate.load_built_in(BLANK));

      try
      {
         add_folder(Path.Combine(EngineFolder.required, SAMPLES), TemplateOrigin.Engine);
      }
      catch (DocumentError e)
      {
         problems.Add(e.Message);
      }

      if (reference_folder() is string reference)
      {
         add_folder(Path.Combine(reference, TEMPLATES), TemplateOrigin.Reference);
      }

      foreach ((string plugin, string path) in of_plugins ?? [])
      {
         add(() => GameTemplate.load(path, TemplateOrigin.Plugin, plugin), $"plugin {plugin}: ");
      }

      return (found, problems);
   }

   /// <summary>The manifests of a name in the folders directly inside a folder, in order.</summary>
   public static List<string> manifests_in(string folder, string name)
   {
      return Directory.Exists(folder)
         ? Directory.EnumerateDirectories(folder).Order(PlainPath.order).Select(inner => Path.Combine(inner, name))
                    .Where(File.Exists).ToList()
         : [];
   }

   private static string? reference_folder()
   {
      List<string> candidates = [];

      if (Environment.GetEnvironmentVariable(REFERENCE_VARIABLE) is { Length: > 0 } named)
      {
         candidates.Add(named);
      }

      if (EngineFolder.path is string engine && Path.GetDirectoryName(engine) is string beside)
      {
         candidates.AddRange(reference_folders.Select(name => Path.Combine(beside, name)));
      }

      return candidates.FirstOrDefault(folder => Directory.Exists(Path.Combine(folder, TEMPLATES)));
   }

   /// <summary>Copies a template's files into a folder and notes the template in each of its manifests.</summary>
   /// <param name="template">The template.</param>
   /// <param name="folder">The folder; the files keep their places below it.</param>
   /// <param name="parts">The parts copied, or null for all.</param>
   /// <returns>The files written.</returns>
   /// <exception cref="DocumentError">A file is there already; nothing is written.</exception>
   public static List<string> apply(GameTemplate template, string folder, IReadOnlyList<string>? parts = null)
   {
      List<string> files = template.files(parts);
      List<string> targets = files.Select(file => Path.Combine(folder, file)).ToList();
      List<string> taken = targets.Where(Path.Exists).ToList();

      if (taken.Count > 0)
      {
         throw new DocumentError($"applying {template.id} would overwrite {string.Join(", ", taken)}");
      }

      foreach ((string file, string target) in files.Zip(targets))
      {
         Directory.CreateDirectory(Path.GetDirectoryName(target)!);
         File.WriteAllBytes(target, template.read(file));

         if (target.EndsWith(JSON) && PlainPath.try_read(target) is JsonObject data && data.ContainsKey("schema"))
         {
            data.child_or_new("editor")["template"] = noted(template);
            JsonText.save(target, data);
         }
      }

      return targets;
   }

   /// <summary>What a manifest's "editor" remembers of the template it came from.</summary>
   public static JsonObject noted(GameTemplate template)
   {
      return new JsonObject { ["id"] = template.id, ["version"] = template.version };
   }

   /// <summary>The manifests a project manifest names among some files, by its key.</summary>
   public static OrderedDictionary<string, string> game_manifests(IEnumerable<string> files)
   {
      OrderedDictionary<string, string> found = [];

      foreach (string file in files.Where(file => file.EndsWith(JSON)))
      {
         if (PlainPath.try_read(file)?.text("schema") is string schema &&
             game_keys.TryGetValue(schema, out string? key))
         {
            found.TryAdd(key, file);
         }
      }

      return found;
   }
}
