using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Text;

namespace Jade.Core.Builds;

/// <summary>A list of battle logic items a game can leave out.</summary>
/// <param name="key">Its key in the manifest.</param>
/// <param name="kind">What one item is called.</param>
/// <param name="category">Where the usage report counts the items.</param>
/// <param name="names">The items.</param>
internal sealed record EffectList(string key, string kind, string category, params IReadOnlyList<string> names);

/// <summary>The manifest of the engine's parts a game leaves out (capsule.exclude/1).</summary>
internal static class ExclusionManifest
{
   public const string SCHEMA = "capsule.exclude/1";
   public const string MODULES = "modules";
   public const string SCRIPT_OPS = "script_ops";

   /// <summary>The manifest made for a project that names none, seen from the game's folder.</summary>
   public const string DEFAULT_FILE = "reference/exclude.json";

   private const string PROJECT_KEY = "exclude";

   /// <summary>The engine modules a game can leave out.</summary>
   public static readonly IReadOnlySet<string> excludable =
      new HashSet<string> { "combine", "growth", "monster", "seq", "storage" };

   /// <summary>The battle logic items a game can leave out.</summary>
   public static readonly IReadOnlyList<EffectList> effect_lists =
   [
      new("effect_ops", "op", "effect.op", "RecruitRate", "TransformsWith", "KeepItem"),
      new("effect_refs", "read", "effect.ref", "encounter_method", "map_kind", "battle_kind", "time_of_day", "caught",
          "base_stat"),
      new("effect_hooks", "hook", "effect.hook", "recruited"),
   ];

   private static readonly IReadOnlyList<string> lists =
      [MODULES, SCRIPT_OPS, .. effect_lists.Select(list => list.key)];

   private static readonly IReadOnlySet<string> keys =
      new HashSet<string> { "schema", "game", "generated_from", "about" }.Concat(lists).ToHashSet();

   /// <summary>The script commands a game can leave out: those of the engine's own script machine.</summary>
   public static List<string> script_ops()
   {
      return JsonText.load(Path.Combine(EngineFolder.required, "src", "script", "script_vm.json")).array_or_new("ops")
                     .objects().Where(op => op.text("kind") == "generic").OrderBy(op => op.integer("id", 0))
                     .Select(op => op.text("name")!).ToList();
   }

   /// <summary>The names a list of a manifest holds.</summary>
   public static IEnumerable<string> names(JsonObject? manifest, string key)
   {
      return manifest?.array(key)?.objects().Select(item => item.text("name")!) ?? [];
   }

   /// <summary>Reads a manifest.</summary>
   /// <exception cref="DocumentError">It cannot be read or breaks a rule.</exception>
   public static JsonObject load(string path)
   {
      JsonObject manifest;

      try
      {
         manifest = JsonText.load(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Text.Json.JsonException)
      {
         throw new DocumentError($"{path}: {e.Message}");
      }

      check(manifest, $"{path}: ");
      return manifest;
   }

   /// <summary>The manifest's path a project names, or null.</summary>
   /// <exception cref="DocumentError">The project's entry is no path.</exception>
   public static string? path_of(Document project)
   {
      return project.data.get(PROJECT_KEY) switch
      {
         null => null,
         string { Length: > 0 } file => PathText.real(Path.Combine(ProjectManifest.game_folder(project), file)),
         _ => throw new DocumentError($"{JsonText.repr(PROJECT_KEY)} must be a path relative to the game folder"),
      };
   }

   /// <summary>The manifest a project names, or null when there is none yet.</summary>
   public static JsonObject? of(Document project) =>
      path_of(project) is string path && File.Exists(path) ? load(path) : null;

   /// <summary>Writes the manifest, and names it in the project if that names none.</summary>
   /// <returns>Its path, and whether the project changed.</returns>
   public static (string path, bool is_added) save(Document project, JsonObject manifest)
   {
      check(manifest, "");
      string? named = path_of(project);
      string path = named ?? PathText.real(Path.Combine(ProjectManifest.game_folder(project), DEFAULT_FILE));
      Directory.CreateDirectory(Path.GetDirectoryName(path)!);
      JsonText.save(path, manifest, new JsonLayout(1, false));

      if (named is null)
      {
         project.edit("Name the exclusion manifest", () => project.data[PROJECT_KEY] = DEFAULT_FILE);
      }

      return (path, named is null);
   }

   private static void check(JsonObject manifest, string where)
   {
      if (manifest.text("schema") != SCHEMA)
      {
         throw new DocumentError($"{where}schema must be {SCHEMA}");
      }

      List<string> unknown = manifest.Keys.Where(key => !keys.Contains(key)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"{where}unknown key(s) {string.Join(", ", unknown)}");
      }

      foreach (string key in lists)
      {
         if (manifest.get(key, new JsonArray()) is not JsonArray items)
         {
            throw new DocumentError($"{where}{key} must be a list");
         }

         if (items.Any(item => item is not JsonObject entry || entry.text("name") is null ||
                               entry.Keys.Any(name => name is not ("name" or "reason"))))
         {
            throw new DocumentError($$"""{{where}}{{key}}: each item is {"name": ..., "reason": ...}""");
         }
      }
   }
}
