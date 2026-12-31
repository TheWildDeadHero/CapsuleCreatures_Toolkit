using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>An entry of a bestiary.</summary>
/// <param name="key">Its key.</param>
/// <param name="species">Its species, or null.</param>
public sealed record BestiaryEntry(string key, string? species);

/// <summary>A group of the world's maps.</summary>
/// <param name="name">Its name.</param>
/// <param name="maps">Its maps.</param>
public sealed record BestiaryArea(string name, IReadOnlyList<string> maps);

/// <summary>A numbering of entries.</summary>
/// <param name="name">Its name.</param>
/// <param name="entries">The numbers of its entries, the first is 1; null: every entry.</param>
/// <param name="scope">The level of the worlds tree it belongs to, or null.</param>
/// <param name="is_from_habitat">Whether it lists the entries that live in its scope; <paramref name="entries"/> then
/// comes with the places.</param>
public sealed record BestiaryDex(string name, IReadOnlyList<int>? entries, (string kind, string name)? scope,
                                 bool is_from_habitat = false);

/// <summary>How common a species is.</summary>
/// <param name="name">The tier's name.</param>
/// <param name="least">The least share of a table.</param>
public sealed record RarityTier(string name, Fraction least)
{
   /// <summary>The tier of a share: the first one it reaches, else the rarest.</summary>
   public static int of(Fraction share, IReadOnlyList<RarityTier> tiers)
   {
      return tiers.Index().Where(tier => share.CompareTo(tier.Item.least) >= 0).Select(tier => tier.Index)
                  .FirstOrDefault(tiers.Count - 1);
   }
}

/// <summary>A function of a bestiary.</summary>
/// <param name="name">Its name.</param>
/// <param name="kind">Its kind.</param>
/// <param name="tiers">The habitat's tiers.</param>
/// <param name="source">What the file says of it.</param>
public sealed record BestiaryFunction(string name, string kind, IReadOnlyList<RarityTier> tiers, JsonObject source);

/// <summary>Reads the entries, areas, dexes and functions of a bestiary.</summary>
internal static class BestiaryParts
{
   private const int MAX_ENTRIES = 0xFFFF;
   private const int MAX_AREAS = 0xFFFE;
   private const int MAX_DEXES = 32;
   private const int MAX_TIERS = 32;
   private static readonly string[] levels = ["world", "region", "subregion"];

   /// <summary>The entries.</summary>
   public static List<BestiaryEntry> entries(object? raw, string where)
   {
      if (raw is not JsonArray { Count: >= 1 and <= MAX_ENTRIES } listed)
      {
         throw new ManifestError($"{where}: entries lists 1 to {MAX_ENTRIES} entries");
      }

      HashSet<string> taken = [];
      List<BestiaryEntry> found = [];

      foreach ((int i, object? value) in listed.Index())
      {
         string at = $"{where}: entries[{i}]";
         JsonObject entry = check_keys(value, "entry", at);
         string key = name_of(entry, "key", at, taken);
         object? species = entry.get("species");
         found.Add(species is null or string && (species as string)?.Trim().Length != 0
                      ? new BestiaryEntry(key, species as string)
                      : throw new ManifestError($"{at} ({key}): species names a species of the battle manifest"));
      }

      return found;
   }

   /// <summary>The areas.</summary>
   /// <param name="raw">What the file gives.</param>
   /// <param name="where">The file.</param>
   /// <param name="world_maps">The world's maps, or null when no world is known.</param>
   public static List<BestiaryArea> areas(object? raw, string where, IReadOnlyList<string>? world_maps)
   {
      if ((raw ?? new JsonArray()) is not JsonArray { Count: <= MAX_AREAS } listed)
      {
         throw new ManifestError($"{where}: areas lists up to {MAX_AREAS} areas");
      }

      HashSet<string> taken = [];
      HashSet<string>? known = world_maps?.ToHashSet();
      List<BestiaryArea> found = [];

      foreach ((int i, object? value) in listed.Index())
      {
         string at = $"{where}: areas[{i}]";
         JsonObject area = check_keys(value, AREA, at);
         string name = name_of(area, "name", at, taken);

         if (area.get("maps", new JsonArray()) is not JsonArray maps || !maps.All(map => map is string) ||
             maps.Distinct().Count() != maps.Count)
         {
            throw new ManifestError($"{at} ({name}): maps lists the world's map names, each once");
         }

         List<string> names = maps.OfType<string>().ToList();

         if (known is not null && names.Find(map => !known.Contains(map)) is string unknown)
         {
            throw new ManifestError($"{at} ({name}): unknown map {JsonText.repr(unknown)} (the world's: " +
                                    $"{string.Join(", ", world_maps!)})");
         }

         found.Add(new BestiaryArea(name, names));
      }

      return found;
   }

   /// <summary>The dexes; one of every entry when the file gives none.</summary>
   public static List<BestiaryDex> dexes(object? raw, IReadOnlyList<BestiaryEntry> entries, string where)
   {
      if ((raw ?? new JsonArray([new JsonObject { ["name"] = ALL, ["entries"] = ALL }])) is not JsonArray
          {
             Count: >= 1 and <= MAX_DEXES,
          } listed)
      {
         throw new ManifestError($"{where}: dexes lists 1 to {MAX_DEXES} dexes");
      }

      Dictionary<string, int> numbers = entries.Index().ToDictionary(e => e.Item.key, e => e.Index + 1);
      HashSet<string> taken = [];
      List<BestiaryDex> found = [];

      foreach ((int i, object? value) in listed.Index())
      {
         string at = $"{where}: dexes[{i}]";
         JsonObject dex = check_keys(value, "dex", at);
         string name = name_of(dex, "name", at, taken);
         (string kind, string name)? scope = scope_of(dex.get("scope"), $"{at} ({name})");
         object? given = dex.get("entries", ALL);
         found.Add(given switch
         {
            ALL => new BestiaryDex(name, null, scope),
            HABITAT => scope is null
               ? throw new ManifestError($"{at} ({name}): entries \"{HABITAT}\" needs a scope")
               : new BestiaryDex(name, [], scope, true),
            _ => new BestiaryDex(name, numbered(given, numbers, $"{at} ({name})"), scope),
         });
      }

      return found;
   }

   /// <summary>The functions, each kind at most once.</summary>
   public static List<BestiaryFunction> functions(object? raw, string where)
   {
      if ((raw ?? new JsonArray()) is not JsonArray listed)
      {
         throw new ManifestError($"{where}: functions is a list");
      }

      HashSet<string> taken = [];
      List<BestiaryFunction> found = [];

      foreach ((int i, object? value) in listed.Index())
      {
         string at = $"{where}: functions[{i}]";
         JsonObject function = value as JsonObject ?? throw new ManifestError($"{at}: expected an object");
         string name = name_of(function, "name", at, taken);

         if (function.get("kind") is not string kind || !function_kinds.Contains(kind))
         {
            throw new ManifestError($"{at} ({name}): kind must be one of {string.Join(", ", function_kinds)}");
         }

         check_keys(function, kind, at);

         if (found.Any(other => other.kind == kind))
         {
            throw new ManifestError($"{at} ({name}): a bestiary has at most one {kind} function");
         }

         found.Add(new BestiaryFunction(
            name, kind, kind == HABITAT ? tiers(function.get("tiers"), $"{at} ({name}) tiers") : [], function));
      }

      return found;
   }

   private static (string kind, string name)? scope_of(object? value, string where)
   {
      return value is null ? null
         : value is JsonObject { Count: 1 } scope && scope.First() is { Value: string name } only &&
           levels.Contains(only.Key)
            ? (only.Key, name)
            : throw new ManifestError(
               $"{where}: scope is {{\"world\" | \"region\" | \"subregion\": a level's name}}");
   }

   private static List<int> numbered(object? given, Dictionary<string, int> numbers, string where)
   {
      if (given is not JsonArray { Count: > 0 } keys)
      {
         throw new ManifestError($"{where}: entries is \"all\" or a list of entry keys");
      }

      List<int> found = [];

      foreach (object? key in keys)
      {
         if (key is not string name || !numbers.TryGetValue(name, out int number))
         {
            throw new ManifestError($"{where}: unknown entry {JsonText.repr(key)}");
         }

         if (found.Contains(number))
         {
            throw new ManifestError($"{where}: entry {JsonText.repr(key)} listed twice");
         }

         found.Add(number);
      }

      return found;
   }

   private static List<RarityTier> tiers(object? raw, string where)
   {
      if (raw is null)
      {
         return [];
      }

      if (raw is not JsonArray { Count: >= 1 and <= MAX_TIERS } listed)
      {
         throw new ManifestError($"{where}: lists 1 to {MAX_TIERS} tiers, most common first");
      }

      HashSet<string> taken = [];
      List<RarityTier> found = [];

      foreach ((int i, object? value) in listed.Index())
      {
         string at = $"{where}[{i}]";
         JsonObject tier = check_keys(value, "tier", at);
         string name = name_of(tier, "name", at, taken);
         at = $"{at} ({name})";

         if (!tier.ContainsKey("min"))
         {
            throw new ManifestError(
               $"{at}: needs a min (the least share of a table, e.g. \"20%\", \"1/5\", 0.2 or 0)");
         }

         Fraction least = EncounterCompiler.fraction(tier.get("min"), $"{at} min");

         if (least.numerator > least.denominator)
         {
            throw new ManifestError(
               $"{at}: min {JsonText.repr(tier.get("min"))} is above the whole table (1, \"100%\")");
         }

         if (found.Count > 0 && least.CompareTo(found[^1].least) >= 0)
         {
            throw new ManifestError($"{at}: min must be below the tier before's ({found[^1].name}); tiers go from " +
                                    "the most common to the rarest");
         }

         found.Add(new RarityTier(name, least));
      }

      return found;
   }
}
