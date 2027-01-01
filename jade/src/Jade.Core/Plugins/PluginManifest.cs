using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Plugins;

/// <summary>A plugin's plugin.json.</summary>
internal sealed partial class PluginManifest
{
   /// <summary>The name of a plugin's manifest.</summary>
   public const string FILE = "plugin.json";

   private const string SCHEMA = "capsule.plugin/1";

   private static readonly IReadOnlyList<string> keys =
   [
      "schema", "id", "version", "api", "requires", "extension", "connector", "pure_python_deps", "title", "cli",
      "editor",
   ];

   /// <summary>Checks a manifest.</summary>
   /// <param name="folder">The plugin's folder.</param>
   /// <param name="value">What its plugin.json holds.</param>
   /// <exception cref="DocumentError">It breaks a rule.</exception>
   public PluginManifest(string folder, object? value)
   {
      string where = Path.Combine(folder, FILE);
      DocumentError wrong(string problem) => new($"{where}: {problem}");

      JsonObject data = value as JsonObject ?? throw wrong("expected an object");
      List<string> unknown = data.Keys.Where(key => !keys.Contains(key)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw wrong($"unknown key(s) {string.Join(", ", unknown)}");
      }

      if (data.text("schema") != SCHEMA)
      {
         throw wrong($"schema must be '{SCHEMA}'");
      }

      this.folder = PathText.real(folder);
      id = is_id(data.get("id")) ? data.text("id")! : throw wrong(
         $"id must be reverse-domain style (e.g. \"acme.day_cycle\"), got {JsonText.repr(data.get("id"))}");
      checked_version(data.get("version"), where);
      version = data.text("version")!;
      api = data.get("api") is long and > 0 ? data.integer("api", 0)
         : throw wrong("api must be the plugin API number (an integer)");
      JsonObject requires = data.get("requires", new JsonObject()) as JsonObject ?? throw wrong(REQUIRES);

      if (requires.Keys.Any(key => key is not ("capsule_studio" or "plugins")))
      {
         throw wrong(REQUIRES);
      }

      if (requires.ContainsKey("capsule_studio"))
      {
         studio = checked_requirement(requires.get("capsule_studio"), where);
      }

      JsonArray needed = requires.get("plugins", new JsonArray()) as JsonArray ?? throw wrong(NEEDED);
      plugins = needed.All(is_id) ? needed.Cast<string>().ToList() : throw wrong(NEEDED);
      extension = module(data, "extension", where);
      connector = module(data, "connector", where);

      if (extension is null && connector is null)
      {
         throw wrong("a plugin has an extension, a connector, or both");
      }

      if (data.get("pure_python_deps", new JsonArray()) is not JsonArray wheels || !wheels.All(w => w is string))
      {
         throw wrong("pure_python_deps lists wheel file names");
      }

      if (data.get("cli") is not null)
      {
         throw wrong("cli (a short command name) is for the studio's own extensions; other plugins' commands run as " +
                     $"'capsule-studio {id} COMMAND'");
      }

      title = data.text("title") is { Length: > 0 } given ? given : id;
   }

   private const string REQUIRES = "requires holds capsule_studio and plugins";
   private const string NEEDED = "requires.plugins lists plugin ids";

   /// <summary>The plugin's folder.</summary>
   public string folder { get; }

   /// <summary>The plugin's id.</summary>
   public string id { get; }

   /// <summary>Its version.</summary>
   public string version { get; }

   /// <summary>The number of the plugin interface it is written for.</summary>
   public long api { get; }

   /// <summary>The Studio releases it needs, or null for any.</summary>
   public string? studio { get; }

   /// <summary>The plugins it needs.</summary>
   public IReadOnlyList<string> plugins { get; }

   /// <summary>The Python module with what it adds to the editor, or null.</summary>
   public string? extension { get; }

   /// <summary>The Python module with its connector, or null.</summary>
   public string? connector { get; }

   /// <summary>Its name for the user.</summary>
   public string title { get; }

   /// <summary>Reads a plugin's manifest.</summary>
   /// <exception cref="DocumentError">It cannot be read or breaks a rule.</exception>
   public static PluginManifest read(string folder)
   {
      string path = Path.Combine(folder, FILE);

      try
      {
         return new PluginManifest(folder, ManifestFiles.json(path));
      }
      catch (UnreadableFile e)
      {
         throw new DocumentError(e.is_refused ? $"{path}: cannot read ({e.reason})" : $"{path}: {e.reason}");
      }
   }

   private static bool is_id(object? value) => value is string text && plugin_id().IsMatch(text);

   private static void checked_version(object? value, string where)
   {
      try
      {
         CalendarVersion.parse(value);
      }
      catch (DocumentError e)
      {
         throw new DocumentError($"{where}: {e.Message}");
      }
   }

   private static string checked_requirement(object? value, string where)
   {
      try
      {
         string requirement = value as string ?? throw new DocumentError("a requirement is a text");
         CalendarVersion.satisfies(CalendarVersion.STUDIO, requirement);
         return requirement;
      }
      catch (DocumentError e)
      {
         throw new DocumentError($"{where}: requires.capsule_studio: {e.Message}");
      }
   }

   private static string? module(JsonObject data, string kind, string where)
   {
      return data.get(kind) switch
      {
         null => null,
         JsonObject { Count: 1 } part when part.text("module") is string name => name,
         _ => throw new DocumentError($"{where}: {kind} is {{\"module\": \"package.module\"}}"),
      };
   }

   [GeneratedRegex(@"\A[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+\z")]
   private static partial Regex plugin_id();
}
