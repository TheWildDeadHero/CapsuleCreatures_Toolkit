using System.Collections.Frozen;
using System.Numerics;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>The words and limits of a bestiary file, and the checks its parts share.</summary>
public static class BestiaryFormat
{
   /// <summary>The file's schema.</summary>
   public const string SCHEMA = "capsule.bestiary/1";

   /// <summary>A whole number.</summary>
   public const string NUMBER = "number";

   /// <summary>A text.</summary>
   public const string TEXT = "text";

   /// <summary>One of a parameter's own names.</summary>
   public const string CHOICE = "choice";

   /// <summary>Any of a parameter's own names.</summary>
   public const string FLAGS = "flags";

   /// <summary>A species of the battle data.</summary>
   public const string SPECIES = "species";

   /// <summary>An area of the bestiary.</summary>
   public const string AREA = "area";

   /// <summary>Several values of one of the other kinds.</summary>
   public const string LIST = "list";

   /// <summary>A value fixed by the build.</summary>
   public const string ROM = "rom";

   /// <summary>A value that comes from play.</summary>
   public const string SAVE = "save";

   /// <summary>The function that computes where species live.</summary>
   public const string HABITAT = "habitat";

   /// <summary>The function that decides what an entry shows.</summary>
   public const string REVEAL = "reveal";

   /// <summary>The function that lists what creatures without an owner hold.</summary>
   public const string HELD_ITEMS = "held_items";

   /// <summary>The function that counts research.</summary>
   public const string RESEARCH = "research";

   /// <summary>A dex of every entry.</summary>
   public const string ALL = "all";

   /// <summary>The condition that asks the research level.</summary>
   public const string RESEARCH_LEVEL = "research_level";

   /// <summary>The condition that asks a counter.</summary>
   public const string AT_LEAST = "at_least";

   /// <summary>The event a task may limit to one move.</summary>
   public const string MOVE_USED = "move_used";

   /// <summary>What functions' numbers start at, above every parameter's.</summary>
   public const int FUNCTION_SUBJECT = 0x80;

   /// <summary>The number of no species, no area.</summary>
   public const int NO_VALUE = 0xFFFF;

   /// <summary>Most records of a table.</summary>
   public const int MAX_RECORDS = 0xFFFF;

   /// <summary>The kinds of a value, without the list.</summary>
   public static IReadOnlyList<string> kinds { get; } = [NUMBER, TEXT, CHOICE, FLAGS, SPECIES, AREA];

   /// <summary>Where a value comes from.</summary>
   public static IReadOnlyList<string> storages { get; } = [ROM, SAVE];

   /// <summary>The kinds of a function.</summary>
   public static IReadOnlyList<string> function_kinds { get; } = [HABITAT, REVEAL, HELD_ITEMS, RESEARCH];

   /// <summary>What raises a research task's counter.</summary>
   public static IReadOnlyList<string> task_events { get; } =
      ["recruited", "defeated", "transformed", "form_changed", MOVE_USED, "seen"];

   /// <summary>The keys of each part. An area parameter's are under <see cref="AREA_PARAMETER"/>.</summary>
   public static IReadOnlyDictionary<string, FrozenSet<string>> keys { get; } =
      new Dictionary<string, FrozenSet<string>>
      {
         ["file"] = ["schema", "id", "entries", "dexes", "parameters", "areas", "functions", "values"],
         ["entry"] = ["key", "species"],
         ["dex"] = ["name", "entries", "scope"],
         [AREA] = ["name", "maps"],
         [HELD_ITEMS] = ["name", "kind"],
         [HABITAT] = ["name", "kind", "tiers"],
         ["tier"] = ["name", "min"],
         [REVEAL] = ["name", "kind", "rules"],
         ["reveal_rule"] = ["params", "when"],
         [AT_LEAST] = ["param", "at_least"],
         [RESEARCH_LEVEL] = ["research_level", "research"],
         [RESEARCH] = ["name", "kind", "tasks", "levels"],
         ["task"] = ["name", "event", "move", "counter", "steps", "points", "entries"],
         ["override"] = ["add", "remove", "hidden"],
         [NUMBER] = ["name", "kind", "storage", "default", "bits", "min", "max"],
         [TEXT] = ["name", "kind", "storage", "default", "max"],
         [CHOICE] = ["name", "kind", "storage", "default", "choices"],
         [FLAGS] = ["name", "kind", "storage", "default", "flags"],
         [SPECIES] = ["name", "kind", "storage", "default"],
         [AREA_PARAMETER] = ["name", "kind", "storage", "default"],
         [LIST] = ["name", "kind", "storage", "default", "of", "length", "bits", "min", "max", "choices", "flags"],
      };

   /// <summary>The keys of an area parameter: "area" itself is the area's own part.</summary>
   public const string AREA_PARAMETER = "area_param";

   /// <summary>An object with only the keys of its part.</summary>
   /// <exception cref="ManifestError">It is none, or has others.</exception>
   internal static JsonObject check_keys(object? value, string part, string where)
   {
      if (value is not JsonObject found)
      {
         throw new ManifestError($"{where}: expected an object");
      }

      FrozenSet<string> allowed = keys[part];
      List<string> unknown = found.Keys.Where(key => !allowed.Contains(key)).Order(PythonText.order).ToList();
      return unknown.Count == 0 ? found : throw new ManifestError(
         $"{where}: unknown key(s) {string.Join(", ", unknown)} " +
         $"(allowed: {string.Join(", ", allowed.Order(PythonText.order))})");
   }

   /// <summary>A name no other part of its list has.</summary>
   /// <param name="from">The part.</param>
   /// <param name="key">The key of its name.</param>
   /// <param name="where">Where it is.</param>
   /// <param name="taken">The names before it; this one is added.</param>
   internal static string name_of(JsonObject from, string key, string where, HashSet<string> taken)
   {
      return from.get(key) is not string name || name.Trim().Length == 0
         ? throw new ManifestError($"{where}: needs a {key}")
         : taken.Add(name)
            ? name
            : throw new ManifestError($"{where}: {key} {JsonText.repr(name)} given twice");
   }

   /// <summary>A whole number inside a range.</summary>
   internal static long integer(object? value, long lowest, long highest, string where)
   {
      return value is long number && number >= lowest && number <= highest
         ? number
         : throw new ManifestError($"{where}: expected an integer {lowest} to {highest}, got {JsonText.repr(value)}");
   }

   /// <summary>Numbers that rise.</summary>
   internal static bool is_rising(IReadOnlyList<long> numbers) =>
      numbers.Zip(numbers.Skip(1)).All(p => p.First < p.Second);

   /// <summary>The numbers of the bits that are set, the lowest first.</summary>
   public static IEnumerable<int> bits_of(uint mask)
   {
      return Enumerable.Range(0, BitOperations.Log2(mask | 1) + 1).Where(bit => (mask >> bit & 1) != 0);
   }

   /// <summary>What other checks refuse, told as this file's.</summary>
   /// <param name="before">What the message starts with.</param>
   /// <param name="read">The reading.</param>
   internal static T told_as<T>(string before, Func<T> read)
   {
      try
      {
         return read();
      }
      catch (ManifestError e)
      {
         throw new ManifestError($"{before}{e.Message}");
      }
   }
}
