using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Builds;

/// <summary>An engine module in a game's build.</summary>
/// <param name="name">The module.</param>
/// <param name="used_by">What of the game's data uses it.</param>
internal sealed record ModuleUsage(string name, IReadOnlyList<string> used_by)
{
   /// <summary>Whether a game can leave it out.</summary>
   public bool is_excludable { get; init; }

   /// <summary>Whether the build offers to leave it out.</summary>
   public bool is_suggested { get; init; }

   /// <summary>Whether only the game's own code calls it.</summary>
   public bool is_called_by_code { get; init; }

   /// <summary>The bytes it takes in the GBA program, or null when they are not known.</summary>
   public long? gba_bytes { get; init; }
}

/// <summary>A script command or an item of the battle logic in a game's build.</summary>
/// <param name="list">The manifest's list it belongs to.</param>
/// <param name="name">Its name.</param>
/// <param name="uses">How often the game uses it.</param>
/// <param name="is_suggested">Whether the build offers to leave it out.</param>
internal sealed record ItemUsage(string list, string name, long uses, bool is_suggested)
{
   /// <summary>Whether nearly every program of the battle logic needs it.</summary>
   public bool is_core => list == ExclusionManifest.EFFECT_OPS && ExclusionManifest.core_ops.Contains(name);
}

/// <summary>What a game's last build used of the engine.</summary>
internal sealed partial class BuildUsage
{
   private const string FOLDER = "usage";
   private const string REPORT_SCHEMA = "capsule.usage-report/1";
   private const string SCRIPT_OPS_USED = "script.op";
   private const string OWN_REASON = "chosen in the studio";

   /// <summary>Kinds of listed symbols that take no memory of their own.</summary>
   private const string WITHOUT_MEMORY = "aANnUwv-";

   private static readonly string[] levels = ["error", "warning", "note"];

   private readonly JsonObject report;

   private BuildUsage(string game, JsonObject report)
   {
      this.game = game;
      this.report = report;
   }

   /// <summary>The game's name.</summary>
   public string game { get; }

   /// <summary>What the build offers to leave out, or null.</summary>
   public JsonObject? suggestion { get; private init; }

   /// <summary>What the build's check of the manifest said: the level and the text.</summary>
   public List<(string level, string text)> findings { get; private init; } = [];

   /// <summary>The listing of the GBA program's symbols, or null.</summary>
   public string? listing { get; private init; }

   private Dictionary<string, long>? linked { get; init; }

   /// <summary>Reads what a build wrote.</summary>
   /// <param name="folder">The build folder.</param>
   /// <param name="project">The game.</param>
   /// <exception cref="DocumentError">The game was not built there, or a file is broken.</exception>
   public static BuildUsage read(string folder, Document project)
   {
      string game = project.data.text("name") is { Length: > 0 } name ? name : throw new DocumentError(
         "the project has no \"name\" (the build names its usage report after it)");
      string file = Path.Combine(folder, FOLDER, game);

      if (!File.Exists(file + ".json"))
      {
         throw new DocumentError($"no usage report at {file}.json (build the game: its target capsule_{game}_usage)");
      }

      JsonObject report = JsonText.load(file + ".json");

      if (report.text("schema") != REPORT_SCHEMA)
      {
         throw new DocumentError($"{file}.json: schema must be {REPORT_SCHEMA}");
      }

      string? listing = Directory.EnumerateFiles(folder, $"capsule_{game}.nm", SearchOption.AllDirectories)
                                 .FirstOrDefault();
      return new BuildUsage(game, report)
      {
         suggestion = File.Exists(file + ".exclude.json") ? ExclusionManifest.load(file + ".exclude.json") : null,
         findings = File.Exists(file + ".exclude-check.txt")
            ? read_findings(File.ReadAllText(file + ".exclude-check.txt"))
            : [],
         listing = listing, linked = listing is null ? null : module_sizes(File.ReadAllText(listing)),
      };
   }

   /// <summary>The engine's modules.</summary>
   public List<ModuleUsage> modules()
   {
      HashSet<string> suggested = ExclusionManifest.names(suggestion, ExclusionManifest.MODULES).ToHashSet();
      return (report.child("modules") ?? []).OrderBy(entry => entry.Key, PythonText.order).Select(entry =>
      {
         JsonObject module = (JsonObject)entry.Value!;
         bool is_excludable = ExclusionManifest.excludable.Contains(entry.Key);
         bool is_suggested = suggested.Contains(entry.Key);
         return new ModuleUsage(entry.Key, module.array("by")?.OfType<string>().ToList() ?? [])
         {
            is_excludable = is_excludable, is_suggested = is_suggested,
            is_called_by_code = is_excludable && module.get("used") is not true && suggestion is not null &&
                                !is_suggested,
            gba_bytes = linked?.GetValueOrDefault(entry.Key),
         };
      }).ToList();
   }

   /// <summary>The script commands.</summary>
   public List<ItemUsage> script_ops()
   {
      return items(ExclusionManifest.SCRIPT_OPS, SCRIPT_OPS_USED, ExclusionManifest.script_ops());
   }

   /// <summary>The items of the battle logic.</summary>
   public List<ItemUsage> effect_items()
   {
      return ExclusionManifest.effect_lists.SelectMany(list => items(list.key, list.category, list.names())).ToList();
   }

   /// <summary>A manifest that leaves out what was chosen; known reasons are kept.</summary>
   /// <param name="chosen">The names chosen in each list.</param>
   /// <param name="old">The manifest there was, or null.</param>
   public JsonObject manifest(IReadOnlyDictionary<string, IReadOnlyList<string>> chosen, JsonObject? old)
   {
      JsonObject made = new()
      {
         ["schema"] = ExclusionManifest.SCHEMA, ["game"] = game,
         ["generated_from"] = suggestion is null ? $"{FOLDER}/{game}.json"
            : suggestion.get("generated_from", $"{FOLDER}/{game}.json"),
      };

      foreach (string key in new[] { ExclusionManifest.MODULES, ExclusionManifest.SCRIPT_OPS }
                  .Concat(ExclusionManifest.effect_lists.Select(list => list.key)))
      {
         Dictionary<string, object?> reasons = [];

         foreach (JsonObject item in new[] { old, suggestion }.SelectMany(from => from?.array(key)?.objects() ?? []))
         {
            reasons[item.text("name")!] = item.get("reason");
         }

         made[key] = new JsonArray(chosen.GetValueOrDefault(key, []).Distinct().Select(name => new JsonObject
         {
            ["name"] = name,
            ["reason"] = reasons.GetValueOrDefault(name) is object reason && PythonValues.is_true(reason)
               ? JsonValues.copy(reason) : OWN_REASON,
         }));
      }

      return made;
   }

   private List<ItemUsage> items(string list, string category, IEnumerable<string> names)
   {
      JsonObject? counts = report.child("used")?.child(category);
      HashSet<string> suggested = ExclusionManifest.names(suggestion, list).ToHashSet();
      return names.Select(name => new ItemUsage(list, name, counts?.integer(name, 0) ?? 0, suggested.Contains(name)))
                  .ToList();
   }

   private static List<(string level, string text)> read_findings(string text)
   {
      return text.ReplaceLineEndings("\n").Split('\n').SelectMany(line => levels.Where(
                     level => line.StartsWith($"{level}: ", StringComparison.Ordinal))
                  .Select(level => (level, line[$"{level}: ".Length..]))).ToList();
   }

   /// <summary>The bytes each engine module takes, from a listing of a program's symbols.</summary>
   private static Dictionary<string, long> module_sizes(string listing)
   {
      string sources = Path.Combine(EngineFolder.required, "src");
      HashSet<string> modules = Directory.Exists(sources)
         ? Directory.EnumerateDirectories(sources).Select(folder => Path.GetFileName(folder)).ToHashSet()
         : [];
      Dictionary<string, long> sizes = [];

      foreach (Match symbol in sized_symbol().Matches(listing.ReplaceLineEndings("\n")))
      {
         if (!WITHOUT_MEMORY.Contains(symbol.Groups["kind"].Value) &&
             SymbolNames.module_of(symbol.Groups["name"].Value, modules) is string module)
         {
            sizes[module] = sizes.GetValueOrDefault(module) +
                            long.Parse(symbol.Groups["size"].Value, NumberStyles.AllowHexSpecifier,
                                       CultureInfo.InvariantCulture);
         }
      }

      return sizes;
   }

   [GeneratedRegex(@"^[0-9a-fA-F]+[ \t]+(?<size>[0-9a-fA-F]+)[ \t]+(?<kind>\S)[ \t]+(?<name>\S+)$",
                   RegexOptions.Multiline)]
   private static partial Regex sized_symbol();
}
