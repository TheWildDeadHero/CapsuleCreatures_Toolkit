using System.Text;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Extensions;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Assets.Extensions;

/// <summary>A game's own commands of the engine's virtual machines, with their uses and sizes.</summary>
internal sealed class VmExtensions
{
   private const string GENERIC = "generic";
   private const string ALIAS = "alias";
   private const string NATIVE = "native";
   private const string SCRIPT_VM = "src/script/script_vm.json";
   private const string SANDBOX = "apps/sandbox_battle_vm/data/sandbox_vm_ext.json";
   private const string SAMPLES = "tests/data/vm_ext";
   private const string USAGE_FILE = "scripts_usage.json";
   private const string NOT_IMPLEMENTED = "Not implemented";
   private const string OTHER = "Other";

   /// <summary>The file with a game's script natives.</summary>
   public const string NATIVES_FILE = "natives_vm_ext.json";

   /// <summary>What the list can be limited to.</summary>
   public static readonly OrderedDictionary<string, IReadOnlyList<string>> filters = new()
   {
      ["All ops"] = [GENERIC, ALIAS, NATIVE], ["Natives"] = [NATIVE], ["Aliases"] = [ALIAS],
      ["Generic ops"] = [GENERIC],
   };

   private static readonly (string start, string label)[] classes =
   [
      ("game-specific", "Game-specific rules"), ("implemented natively", "Implemented, not converted"),
      ("waits for", "Waiting for a feature"), ("stand-in", "Stand-ins"), ("not implemented", NOT_IMPLEMENTED),
      ("unclassified", "Unclassified"),
   ];

   private readonly OrderedDictionary<string, OrderedDictionary<string, long>> usage;

   private VmExtensions(List<VmManifest> manifests, List<string> usage_files, string? sizes)
   {
      usage = VmUsage.read(usage_files);
      List<(string, long)> functions = sizes is null ? [] : VmUsage.functions(sizes);
      (errors, warnings) = VmChecks.of(manifests, usage);
      Dictionary<string, long> own = VmUsage.by_name(functions);
      Dictionary<string, long> spaces = VmUsage.by_namespace(functions);
      rows = manifests.SelectMany(one => one.ops.Values.Select(op => row(one, op, own, spaces))).ToList();
   }

   /// <summary>The commands.</summary>
   public List<VmRow> rows { get; }

   /// <summary>What is wrong with them.</summary>
   public List<string> errors { get; }

   /// <summary>What could be better.</summary>
   public List<string> warnings { get; }

   /// <summary>The tables they are in.</summary>
   public List<string> tables => rows.Select(one => one.manifest.key).Distinct().ToList();

   /// <summary>Reads manifests, records of uses and a listing of a build.</summary>
   /// <exception cref="DocumentError">One of them can't be read.</exception>
   public static VmExtensions load(IReadOnlyList<string> manifests, List<string> usage, string? sizes)
   {
      try
      {
         return new VmExtensions(VmManifestReader.read_all(manifests), usage, sizes);
      }
      catch (Exception error) when (error is ManifestError or IOException or UnauthorizedAccessException or
                                    System.Text.Json.JsonException)
      {
         throw new DocumentError(error.Message);
      }
   }

   /// <summary>The engine's sample of a battle machine's commands.</summary>
   public static string sample() => Path.Combine(EngineFolder.required, SANDBOX);

   /// <summary>The engine's script commands with its sample of natives.</summary>
   public static (List<string> manifests, List<string> usage) script_sample()
   {
      string from = Path.Combine(EngineFolder.required, SAMPLES);
      return ([Path.Combine(EngineFolder.required, SCRIPT_VM), Path.Combine(from, "script_natives_vm_ext.json")],
              [Path.Combine(from, "script_usage.json")]);
   }

   /// <summary>A game's script natives in its folders, with the engine's script commands.</summary>
   public static (List<string> manifests, List<string> usage) of_game(IReadOnlyList<string> folders)
   {
      return ([Path.Combine(EngineFolder.required, SCRIPT_VM), .. first(folders, NATIVES_FILE)],
              first(folders, USAGE_FILE));
   }

   /// <summary>What each table comes to.</summary>
   public List<VmSummary> summary()
   {
      return tables.Select(table =>
      {
         List<VmRow> own = rows.Where(one => one.manifest.key == table).ToList();
         return new VmSummary(table, own.Count, count(own, GENERIC), count(own, ALIAS), count(own, NATIVE),
                              own.Count(one => one.op is { kind: NATIVE, parity: "proven" }),
                              usage.ContainsKey(table) ? own.Count(one => one.uses == 0) : null);
      }).ToList();
   }

   /// <summary>The script natives by why they are natives: how many, and their uses.</summary>
   public List<(string label, int natives, long uses)> native_classes()
   {
      List<string> order = [.. classes.Select(one => one.label), OTHER];
      return rows.Where(one => one.op.kind == NATIVE && one.implemented is not null).GroupBy(label_of)
         .Select(one => (one.Key, one.Count(), one.Sum(row => row.uses ?? 0)))
         .OrderBy(one => order.IndexOf(one.Key.Split(" (")[0])).ThenBy(one => one.Key, StringComparer.Ordinal).ToList();
   }

   /// <summary>The commands that fit.</summary>
   /// <param name="table">Their table, or null.</param>
   /// <param name="kinds">Their kinds.</param>
   /// <param name="text">A part of the name or reason.</param>
   public List<VmRow> filtered(string? table, IReadOnlyList<string> kinds, string text)
   {
      return rows.Where(one => (table is null || one.manifest.key == table) && kinds.Contains(one.op.kind) &&
                               (one.op.name.Contains(text, StringComparison.OrdinalIgnoreCase) ||
                                one.op.reason.Contains(text, StringComparison.OrdinalIgnoreCase))).ToList();
   }

   /// <summary>The natives with their reasons, owners and sizes.</summary>
   public string report()
   {
      StringBuilder made = new();

      foreach (VmSummary one in summary())
      {
         made.Append($"{one.table}: {one.ops} ops, ").Append(one.generic > 0 ? $"{one.generic} generic, " : "")
             .Append($"{one.aliases} aliases ({one.alias_percent}%), {one.natives} natives")
             .Append(one.unused is int unused ? $", {unused} unused\n" : "\n");
      }

      foreach ((string label, int natives, long uses) in native_classes())
      {
         made.Append($"{label}: {natives} natives, {uses} uses\n");
      }

      foreach (VmRow one in rows.Where(one => one.op.kind == NATIVE))
      {
         string size = (one.bytes ?? one.owner_bytes) is long bytes ? $"{bytes} B" : "-";
         made.Append($"{one.manifest.key}\t{VmManifestReader.shown(one.op.id)}\t{one.op.name}\t{one.op.owner}\t" +
                     $"{size}\t{one.op.reason}\n");
      }

      return made.Length > 0 ? made.ToString() : "\n";
   }

   /// <summary>Why a native is one, in a word.</summary>
   public static string class_of(string reason)
   {
      return classes.FirstOrDefault(one => reason.StartsWith(one.start, StringComparison.Ordinal)).label ?? OTHER;
   }

   private static string label_of(VmRow row)
   {
      string label = class_of(row.op.reason);
      return label == NOT_IMPLEMENTED && row.milestone.Length > 0 ? $"{label} ({row.milestone})" : label;
   }

   private static int count(List<VmRow> rows, string kind) => rows.Count(one => one.op.kind == kind);

   private static List<string> first(IReadOnlyList<string> folders, string file)
   {
      return folders.Select(folder => Directory.EnumerateFiles(folder, file, SearchOption.AllDirectories)
                                               .Order(StringComparer.Ordinal).FirstOrDefault())
                    .OfType<string>().Take(1).ToList();
   }

   private VmRow row(VmManifest manifest, VmOp op, Dictionary<string, long> own, Dictionary<string, long> spaces)
   {
      long? uses = usage.TryGetValue(manifest.key, out OrderedDictionary<string, long>? counts)
         ? counts.GetValueOrDefault(op.name) : null;

      if (!manifest.has_script_natives)
      {
         return new VmRow(manifest, op)
         {
            uses = uses, bytes = op.kind == NATIVE && own.TryGetValue(op.symbol, out long bytes) ? bytes : null,
         };
      }

      object? milestone = op.raw.get("milestone");
      return new VmRow(manifest, op)
      {
         uses = uses ?? op.raw.get("uses") as long?, implemented = op.implemented,
         milestone = Checks.is_true(milestone) ? Checks.shown(milestone) : "",
         owner_bytes = spaces.Count > 0 ? VmUsage.of_owner(manifest, op.owner, spaces) : null,
      };
   }
}
