using System.Text.RegularExpressions;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>The names of a bestiary with their numbers, as scripts and the game's code use them.</summary>
public sealed partial class BestiaryNames
{
   private readonly OrderedDictionary<string, int> all = [];
   private readonly Dictionary<string, string> named_by = [];
   private readonly string where;

   private BestiaryNames(string path, IReadOnlyDictionary<string, JsonObject>? open)
   {
      where = Path.GetFileName(path);
      JsonObject data = BestiaryCompiler.load(path, open);
      List<BestiaryEntry> given = BestiaryParts.entries(data.get("entries"), where);
      List<BestiaryParameter> values = BestiaryParameter.read(data.get("parameters"), where);
      List<BestiaryFunction> kinds = BestiaryParts.functions(data.get("functions"), where);
      entries = numbered(given.Select(entry => entry.key), 1);
      parameters = numbered(values.Select(parameter => parameter.name));
      saved = values.Where(parameter => parameter.is_saved).Select(parameter => parameter.name).ToList();
      functions = numbered(kinds.Select(function => function.name), FUNCTION_SUBJECT);
      dexes = numbered(BestiaryParts.dexes(data.get("dexes"), given, where).Select(dex => dex.name));
      areas = numbered(BestiaryParts.areas(data.get("areas"), where, null).Select(area => area.name));
      BestiaryFunction? habitat = kinds.Find(function => function.kind == HABITAT);
      tiers = numbered(habitat?.tiers.Select(tier => tier.name) ?? []);
      JsonObject? research = kinds.Find(function => function.kind == RESEARCH)?.source;
      tasks = numbered(research?.array("tasks")?.objects().Select(
                          task => Overworld.Rules.text_of(task.get("name"))) ?? []);
      name_constants(values, habitat?.name, research?.array("levels")?.Count ?? 0);
   }

   /// <summary>The entries; the first is 1.</summary>
   public IReadOnlyDictionary<string, int> entries { get; }

   /// <summary>The parameters.</summary>
   public IReadOnlyDictionary<string, int> parameters { get; }

   /// <summary>The parameters a save keeps.</summary>
   public IReadOnlyList<string> saved { get; }

   /// <summary>The functions, numbered after the parameters' range.</summary>
   public IReadOnlyDictionary<string, int> functions { get; }

   /// <summary>The areas.</summary>
   public IReadOnlyDictionary<string, int> areas { get; }

   /// <summary>The dexes.</summary>
   public IReadOnlyDictionary<string, int> dexes { get; }

   /// <summary>The habitat's tiers.</summary>
   public IReadOnlyDictionary<string, int> tiers { get; }

   /// <summary>The research's tasks.</summary>
   public IReadOnlyDictionary<string, int> tasks { get; }

   /// <summary>The constants of the generated header.</summary>
   public IReadOnlyDictionary<string, int> constants => all;

   /// <summary>Reads the names of a bestiary, without the world and the battle data.</summary>
   /// <param name="path">The file.</param>
   /// <param name="open">Open documents that replace files, or null.</param>
   /// <exception cref="ManifestError">The file breaks a rule.</exception>
   public static BestiaryNames load(string path, IReadOnlyDictionary<string, JsonObject>? open = null)
   {
      return new BestiaryNames(path, open);
   }

   /// <summary>The names an operand of a script's `dex` statement may give, or null when it takes a number only.
   /// </summary>
   /// <param name="space">What the operand names.</param>
   public IReadOnlyDictionary<string, int>? operands(string? space)
   {
      return space switch
      {
         "entries" => entries,
         "params" => parameters,
         "areas" => areas,
         "dexes" => dexes,
         "subjects" => parameters.Keys.Union(functions.Keys).ToDictionary(
            name => name, name => functions.TryGetValue(name, out int number) ? number : parameters[name]),
         "save_params" => saved.ToDictionary(name => name, name => parameters[name]),
         _ => null,
      };
   }

   private static OrderedDictionary<string, int> numbered(IEnumerable<string> names, int first = 0)
   {
      OrderedDictionary<string, int> numbers = [];

      foreach ((int i, string name) in names.Index())
      {
         numbers[name] = first + i;
      }

      return numbers;
   }

   private void name_constants(List<BestiaryParameter> values, string? habitat, int levels)
   {
      void add_all(string prefix, string what, IReadOnlyDictionary<string, int> names)
      {
         foreach ((string name, int number) in names)
         {
            add($"BESTIARY_{prefix}_{ident(name)}", number, $"{what} {JsonText.repr(name)}");
         }
      }

      void add_owned(string prefix, string what, string owner, IEnumerable<string> names)
      {
         foreach ((int i, string name) in names.Index())
         {
            add($"BESTIARY_{prefix}_{ident(owner)}_{ident(name)}", i, $"{what} {owner}.{name}");
         }
      }

      add_all("PARAM", "parameter", parameters);
      all["NUM_BESTIARY_PARAMS"] = parameters.Count;

      foreach (BestiaryParameter parameter in values)
      {
         add_owned("CHOICE", "choice", parameter.name, parameter.choices);
         add_owned("FLAG", "flag", parameter.name, parameter.flags);
      }

      add_all("DEX", "dex", dexes);
      all["NUM_BESTIARY_DEXES"] = dexes.Count;
      add_all("AREA", "area", areas);
      all["NUM_BESTIARY_AREAS"] = areas.Count;
      add_all("ENTRY", "entry", entries);
      all["NUM_BESTIARY_ENTRIES"] = entries.Count;
      add_all("FUNCTION", "function", functions);
      add_owned("TIER", "tier", habitat ?? "", tiers.Keys);
      all["NUM_BESTIARY_TIERS"] = tiers.Count;
      add_all("TASK", "task", tasks);
      all["NUM_BESTIARY_TASKS"] = tasks.Count;
      all["NUM_BESTIARY_RESEARCH_LEVELS"] = levels;
   }

   private void add(string constant, int number, string what)
   {
      all[constant] = named_by.TryAdd(constant, what) ? number : throw new ManifestError(
         $"{where}: {what} and {named_by[constant]} both give the identifier {constant}");
   }

   private static string ident(string name)
   {
      string made = other_characters().Replace(name, "_").Trim('_').ToUpperInvariant();
      return made.Length > 0 && !char.IsAsciiDigit(made[0]) ? made : $"N{made}";
   }

   [GeneratedRegex("[^0-9A-Za-z]+")]
   private static partial Regex other_characters();
}
