using System.Globalization;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Extensions;

/// <summary>What else is known about commands: how often the banks use them, and what they take on the
/// device.</summary>
internal static class VmUsage
{
   private const string SCHEMA = "capsule.vm-usage/1";
   private const string SCRIPT_SCHEMA = "capsule.usage/1";
   private const string ANONYMOUS = "(anonymous namespace)";

   private static readonly (string category, string key)[] script_tables =
      [("script.op", "script"), ("script.native", "script:native")];

   /// <summary>The uses of each command by table.</summary>
   /// <exception cref="ManifestError">A file is no record of uses.</exception>
   public static OrderedDictionary<string, OrderedDictionary<string, long>> read(IEnumerable<string> paths)
   {
      OrderedDictionary<string, OrderedDictionary<string, long>> made = [];

      foreach (string path in paths)
      {
         JsonObject raw = JsonText.load(path);
         string file = Path.GetFileName(path);

         if (raw.text("schema") == SCRIPT_SCHEMA)
         {
            foreach ((string category, string key) in script_tables)
            {
               add(made, key, VmManifestReader.part(VmManifestReader.part(raw, "used", file), category, file), path);
            }
         }
         else if (raw.text("schema") == SCHEMA)
         {
            string vm = raw.get("vm", new JsonArray()) is not (JsonArray or JsonObject) ? Checks.shown(raw["vm"])
               : throw new ManifestError("'vm'");
            add(made, VmManifest.key_of(vm, Checks.shown(raw.get("table", VmManifest.MAIN_TABLE))),
                VmManifestReader.part(raw, "ops", file), path);
         }
         else
         {
            throw new ManifestError($"{file}: schema must be {SCHEMA} or {SCRIPT_SCHEMA}");
         }
      }

      return made;
   }

   /// <summary>The bytes of the functions a listing of a build names (nm -S -C).</summary>
   public static List<(string name, long bytes)> functions(string listing)
   {
      const int FIELDS = 4;
      const int SIZE = 1;
      const int TYPE = 2;
      List<(string, long)> made = [];

      foreach (string line in File.ReadLines(listing))
      {
         string[] parts = line.Split((char[]?)null, FIELDS, StringSplitOptions.RemoveEmptyEntries);

         if (parts.Length != FIELDS || parts[TYPE] is not ("t" or "T" or "w" or "W"))
         {
            continue;
         }

         made.Add(long.TryParse(parts[SIZE], NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture,
                                out long bytes)
            ? (parts[^1], bytes)
            : throw new ManifestError($"invalid literal for int() with base 16: {Checks.quote(parts[SIZE])}"));
      }

      return made;
   }

   /// <summary>The bytes by the functions' own names.</summary>
   public static Dictionary<string, long> by_name(IEnumerable<(string name, long bytes)> functions)
   {
      return functions.GroupBy(one => one.name.Replace(ANONYMOUS, "", StringComparison.Ordinal).Split('(')[0]
                                              .Split("::")[^1].Split('.')[0])
                      .ToDictionary(one => one.Key, one => one.Sum(part => part.bytes));
   }

   /// <summary>The bytes by the namespaces the functions are in.</summary>
   public static Dictionary<string, long> by_namespace(IEnumerable<(string name, long bytes)> functions)
   {
      return functions.GroupBy(one => string.Join("::", one.name.Replace(ANONYMOUS + "::", "", StringComparison.Ordinal)
                                                           .Split('(')[0].Split("::")[..^1]))
                      .ToDictionary(one => one.Key, one => one.Sum(part => part.bytes));
   }

   /// <summary>The bytes of an owner's namespaces, or null when the manifest names none.</summary>
   public static long? of_owner(VmManifest manifest, string owner, Dictionary<string, long> namespaces)
   {
      object? named = manifest.dispatch.child("owners")?.get(owner);
      List<string> roots = named is JsonArray several ? several.OfType<string>().ToList()
         : named is string { Length: > 0 } one ? [one] : [];
      return roots.Count == 0 ? null
         : namespaces.Where(one => roots.Any(root => one.Key == root ||
                                                     one.Key.StartsWith(root + "::", StringComparison.Ordinal)))
                     .Sum(one => one.Value);
   }

   private static void add(OrderedDictionary<string, OrderedDictionary<string, long>> made, string key, JsonObject ops,
                           string path)
   {
      made.TryAdd(key, []);

      foreach ((string name, object? count) in ops)
      {
         made[key][name] = made[key].GetValueOrDefault(name) + (count is long number ? number : throw new ManifestError(
            $"{Path.GetFileName(path)}: {name}: {JsonText.repr(count)} is no count"));
      }
   }
}
