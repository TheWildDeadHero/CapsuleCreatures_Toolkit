using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The names of what a battle happens in: ways to meet creatures, kinds of maps, times of day.</summary>
internal static class Contexts
{
   private const string KEY = BattleContext.KEY;
   private const string METHODS = BattleContext.ENCOUNTER_METHODS;
   private const string MAPS = BattleContext.MAP_KINDS;
   private const string TIMES = BattleContext.TIMES_OF_DAY;
   private const string TIME_OF_DAY = "time_of_day";
   private const string VALUES = "values";
   private const int SHOWN = 5;

   /// <summary>The lists, and what logic reads them as.</summary>
   public static readonly OrderedDictionary<string, string> READS = new()
   {
      [METHODS] = "field.encounter_method", [MAPS] = "field.map_kind",
      [BattleContext.BATTLE_KINDS] = "field.battle_kind", [TIMES] = "field.time_of_day",
   };

   /// <summary>The names of a list.</summary>
   public static List<string> names(BattleProject project, string key)
   {
      check_list(key);
      JsonObject given = given_in(project);
      return key == TIMES && !given.ContainsKey(key) ? clock_periods(project)
         : given.array(key)?.Select(StructureWords.shown).ToList() ?? [];
   }

   /// <summary>Whether the structure gives a list itself.</summary>
   public static bool is_given(BattleProject project, string key)
   {
      check_list(key);
      return given_in(project).ContainsKey(key);
   }

   /// <summary>What uses a name.</summary>
   public static List<string> uses(BattleProject project, string key, string name)
   {
      check_list(key);
      return follow(project, key, name, null, "");
   }

   /// <summary>Changes the names of a list; a single changed name is a rename that its uses follow.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="key">The list.</param>
   /// <param name="values">Its names, or null for the usual ones.</param>
   /// <returns>What followed.</returns>
   public static List<string> set_names(BattleProject project, string key, IReadOnlyList<string>? values)
   {
      List<string> before = names(project, key);
      List<string> after = values?.ToList() ?? (key == TIMES ? clock_periods(project) : []);
      (string old, string name)? pair = renamed(before, after);

      foreach (string removed in before.Where(one => !after.Contains(one) && one != pair?.old))
      {
         if (uses(project, key, removed) is { Count: > 0 } found)
         {
            throw new DocumentError($"{key} {JsonText.repr(removed)} is still used by: " +
                                    $"{string.Join(", ", LogicReferences.per_owner(found).Take(SHOWN))} (rename it " +
                                    $"in its place instead, or change what uses it first)");
         }
      }

      List<string> followed = [];
      project.guarded(() =>
      {
         if (pair is var (old, name))
         {
            followed.AddRange(follow(project, key, old, name, $"Rename {key} {old}"));
         }

         JsonObject data = project.data_of(KEY);
         JsonObject section = data.child(KEY) ?? [];
         section.put(key, values is null ? null : new JsonArray(values));
         data.put(KEY, section.Count > 0 ? section : null);
      });
      return followed;
   }

   /// <summary>Renames one name; its uses follow.</summary>
   public static List<string> rename(BattleProject project, string key, string old, string name)
   {
      List<string> now = names(project, key);
      name = name.Trim();

      if (!now.Contains(old))
      {
         throw new DocumentError($"{key} has no {JsonText.repr(old)} (names: {NamedList.or_none(now)})");
      }

      return name.Length == 0 ? throw new DocumentError("names can't be empty")
         : name == old ? []
         : now.Contains(name) ? throw new DocumentError($"{key} already has {JsonText.repr(name)}")
         : set_names(project, key, now.Select(one => one == old ? name : one).ToList());
   }

   /// <summary>The names the world gives the lists it shares.</summary>
   public static OrderedDictionary<string, List<string>> of_world(JsonObject world)
   {
      return new OrderedDictionary<string, List<string>>
      {
         [METHODS] = world.objects(METHODS).Where(one => one.ContainsKey(Given.NAME))
                          .Select(one => StructureWords.shown(one[Given.NAME])).ToList(),
         [MAPS] = world.texts(MAPS),
      };
   }

   /// <summary>Takes the world's names over.</summary>
   /// <returns>The lists that changed.</returns>
   public static List<string> take_from(BattleProject project, JsonObject world)
   {
      List<string> changed = [];

      foreach ((string key, List<string> wanted) in of_world(world))
      {
         JsonArray? given = wanted.Count > 0 ? new JsonArray(wanted) : null;

         if (!JsonValues.same(given, given_in(project).get(key)))
         {
            set_names(project, key, wanted.Count > 0 ? wanted : null);
            changed.Add(key);
         }
      }

      return changed;
   }

   /// <summary>Where the names differ from the world's.</summary>
   public static List<string> differences(BattleProject project, JsonObject world)
   {
      return (from one in of_world(world)
              let have = names(project, one.Key)
              where have.Count > 0 && !have.SequenceEqual(one.Value)
              select $"{one.Key}: {string.Join(", ", have)} (the world's: {NamedList.or_none(one.Value)})").ToList();
   }

   private static JsonObject given_in(BattleProject project) => project.data_of(KEY).child(KEY) ?? [];

   private static List<string> clock_periods(BattleProject project)
   {
      const string TRANSFORMATION = "transformation";
      return project.data_of(TRANSFORMATION).child(TRANSFORMATION)?.objects("context_values")
                    .FirstOrDefault(one => one.text(Given.NAME) == TIME_OF_DAY && one.array(VALUES) is not null)
                    ?.array(VALUES)?.Select(StructureWords.shown).ToList() ?? [];
   }

   private static List<string> follow(BattleProject project, string key, string old, string? name, string label)
   {
      return [.. LogicReferences.follow(project, [key], old, name, label),
              .. project.plugins?.Invoke(key, old, name, label) ?? []];
   }

   /// <summary>The one name that got another in its place, or null.</summary>
   public static (string old, string name)? renamed(List<string> before, List<string> after)
   {
      List<(string First, string Second)> changed = before.Zip(after).Where(one => one.First != one.Second).ToList();
      return before.Count == after.Count && changed is [(string old, string name)] && !after.Contains(old) &&
         !before.Contains(name) ? (old, name) : null;
   }

   private static void check_list(string key)
   {
      if (!BattleContext.LISTS.ContainsKey(key))
      {
         throw new DocumentError($"no battle context list {JsonText.repr(key)} (lists: " +
                                 $"{string.Join(", ", BattleContext.LISTS.Keys)})");
      }
   }
}
