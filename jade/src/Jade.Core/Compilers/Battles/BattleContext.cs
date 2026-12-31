using System.Text.RegularExpressions;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>What a battle can be about: the names effect logic reads its surroundings by.</summary>
internal static partial class BattleContext
{
   /// <summary>The structure's key of the section.</summary>
   public const string KEY = "battle_context";

   /// <summary>The list of the ways creatures are met.</summary>
   public const string ENCOUNTER_METHODS = "encounter_methods";

   /// <summary>The list of the kinds of maps.</summary>
   public const string MAP_KINDS = "map_kinds";

   /// <summary>The list of the kinds of battles.</summary>
   public const string BATTLE_KINDS = "battle_kinds";

   /// <summary>The list of the clock's periods.</summary>
   public const string TIMES_OF_DAY = "times_of_day";

   /// <summary>The section's lists with their most names.</summary>
   public static readonly OrderedDictionary<string, int> LISTS = new()
   {
      [ENCOUNTER_METHODS] = 16, [MAP_KINDS] = 254, [BATTLE_KINDS] = 254, [TIMES_OF_DAY] = 254,
   };

   private static readonly HashSet<string> keys = LISTS.Keys.ToHashSet();

   /// <summary>Checks the section.</summary>
   /// <param name="value">The section, or null.</param>
   /// <param name="clock_periods">The periods of the growth rules' clock, used where the section names none.</param>
   /// <param name="where">The structure's file.</param>
   public static OrderedDictionary<string, List<string>> compile(object? value, IReadOnlyList<string> clock_periods,
                                                                 string where)
   {
      string place = $"{where}: {KEY}";

      if ((value ?? new JsonObject()) is not JsonObject given)
      {
         throw new ManifestError($"{place}: an object of name lists ({string.Join(", ", LISTS.Keys)})");
      }

      check_keys(given, keys, place);
      OrderedDictionary<string, List<string>> names = [];

      foreach ((string key, int most) in LISTS)
      {
         names[key] = names_of(given.get(key, new JsonArray()), most, $"{place}.{key}");
      }

      if (!given.ContainsKey(TIMES_OF_DAY))
      {
         names[TIMES_OF_DAY] = clock_periods.ToList();
      }

      return names;
   }

   /// <summary>Checks the lists a world has too: they must be the world's, in its order.</summary>
   /// <param name="names">The section's lists.</param>
   /// <param name="world">The world's lists; one it doesn't name is left out.</param>
   /// <param name="where">The world's file.</param>
   public static void check_world(IReadOnlyDictionary<string, List<string>> names,
                                  IReadOnlyDictionary<string, IReadOnlyList<string>> world, string where)
   {
      foreach (string key in new[] { ENCOUNTER_METHODS, MAP_KINDS })
      {
         List<string> given = names.GetValueOrDefault(key) ?? [];

         if (given.Count > 0 && world.TryGetValue(key, out IReadOnlyList<string>? own) && !given.SequenceEqual(own))
         {
            throw new ManifestError($"{where}: the battle structure's {KEY}.{key} ({string.Join(", ", given)}) must " +
                                    $"be the world's {key} in its order ({listed(own)})");
         }
      }
   }

   /// <summary>The constants for the game's code.</summary>
   public static List<string> write_ids(IReadOnlyDictionary<string, List<string>> names, string source)
   {
      List<string> kinds = names[BATTLE_KINDS];
      List<string> lines = [];
      HashSet<string> seen = [];

      for (int i = 0; i < kinds.Count; i++)
      {
         string constant = $"BATTLE_KIND_{ident(kinds[i])}";

         if (!seen.Add(constant))
         {
            throw new ManifestError($"{source}: two battle kinds give the identifier {constant}");
         }

         lines.Add($"inline constexpr uint8_t {constant} = {i};");
      }

      return kinds.Count == 0 ? [] : [.. lines, $"inline constexpr int NUM_BATTLE_KINDS = {kinds.Count};", ""];
   }

   private static List<string> names_of(object? value, int most, string place)
   {
      if (value is not JsonArray names || names.Count > most)
      {
         throw new ManifestError($"{place}: a list of at most {most} names");
      }

      for (int i = 0; i < names.Count; i++)
      {
         if (names[i] is not string name || !context_name().IsMatch(name))
         {
            throw new ManifestError($"{place}[{i}]: a name (a letter first), got {quote(names[i])}");
         }
      }

      return names.Distinct().Count() == names.Count
         ? names.Cast<string>().ToList()
         : throw new ManifestError($"{place}: a name is given twice");
   }

   [GeneratedRegex(@"^[A-Za-z][A-Za-z0-9_\- ]*\z")]
   private static partial Regex context_name();
}
