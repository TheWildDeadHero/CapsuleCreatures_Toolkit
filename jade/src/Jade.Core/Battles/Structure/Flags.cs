using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The flags of moves and the tags of conditions.</summary>
internal static class Flags
{
   public const string FLAGS = "move_flags";
   public const string TAGS = "tags";
   private const string SUPPRESS = "weather_suppress_tag";

   private static readonly string[] condition_lists =
   [
      "statuses", "weathers", "volatiles", "side_conditions", "field_conditions",
   ];

   private static readonly string[] condition_kinds =
   [
      "status", "weather", "volatile", "side_condition", "field_condition",
   ];

   /// <summary>What one name of a list is called.</summary>
   public static string noun(string which) => which == FLAGS ? "move flag" : "tag";

   /// <summary>Most names of a list.</summary>
   public static int most(string which) => which == FLAGS ? ConditionCompiler.MAX_MOVE_FLAGS : EffectLimits.MAX_TAGS;

   /// <summary>The names of a list.</summary>
   public static List<string> names(BattleProject project, string which) => project.data_of(which).texts(which);

   /// <summary>Finds a name's uses, and gives them a new one.</summary>
   public static List<string> follow(BattleProject project, string which, string old, string? name = null)
   {
      return [.. in_manifests(project, which, old, name),
              .. LogicReferences.follow(project, [which], old, name, $"Rename {noun(which)}")];
   }

   /// <summary>How often each name is used.</summary>
   public static Dictionary<string, int> counts(BattleProject project, string which)
   {
      Dictionary<string, int> logic = LogicReferences.counts(project, which);
      return names(project, which).Distinct().ToDictionary(
         name => name,
         name => in_manifests(project, which, name, null).Count + logic.GetValueOrDefault(name));
   }

   /// <summary>Adds a name.</summary>
   public static void add(BattleProject project, string which, string name, int? at = null)
   {
      name = check_name(project, which, name, null);

      if (names(project, which).Count >= most(which))
      {
         throw new DocumentError($"at most {most(which)} {which} (the engine's limit)");
      }

      live(project, which).insert(name, at);
   }

   /// <summary>Takes a name away.</summary>
   public static void remove(BattleProject project, string which, string name)
   {
      check_there(project, which, name);
      List<string> found = LogicReferences.per_owner(follow(project, which, name));

      if (found.Count > 0)
      {
         throw new DocumentError($"{noun(which)} {JsonText.repr(name)} is still used by: {Given.users(found)}");
      }

      live(project, which).take(name);
   }

   /// <summary>Renames a name; its uses follow.</summary>
   /// <returns>How many did.</returns>
   public static int rename(BattleProject project, string which, string old, string name)
   {
      check_there(project, which, old);
      name = check_name(project, which, name, old);

      if (name == old)
      {
         return 0;
      }

      int count = follow(project, which, old, name).Count;
      JsonArray list = live(project, which);
      list[list.position_of(old)] = name;
      return count;
   }

   /// <summary>Exchanges a name with a neighbour.</summary>
   public static void move(BattleProject project, string which, string name, int by)
   {
      check_there(project, which, name);
      live(project, which).move(name, by);
   }

   /// <summary>The tag whose bearers keep the weather's effects away, or null.</summary>
   public static string? suppress_tag(BattleProject project) => project.data_of(SUPPRESS).text(SUPPRESS);

   /// <summary>Changes that tag.</summary>
   public static void set_suppress_tag(BattleProject project, string? name)
   {
      if (name is not null && !names(project, TAGS).Contains(name))
      {
         throw new DocumentError($"no tag {JsonText.repr(name)} (tags: {NamedList.or_none(names(project, TAGS))})");
      }

      project.data_of(SUPPRESS).put(SUPPRESS, name);
   }

   private static List<string> in_manifests(BattleProject project, string which, string old, string? name)
   {
      JsonObject data = project.merged();
      List<string> found = [];

      if (which == FLAGS)
      {
         foreach (JsonObject one in data.objects(BattleKinds.MOVES))
         {
            one.follow_list("flags", old, name, $"move {named(one)}", found);
         }

         foreach (JsonObject one in data.objects("statuses"))
         {
            one.follow("thawed_by_move", old, name, $"status {named(one)}", found);
         }

         foreach (JsonObject one in data.objects("volatiles"))
         {
            one.child("chain").follow("kept_by", old, name, $"volatile {named(one)} chain", found);
         }

         return found;
      }

      foreach ((string list, string kind) in condition_lists.Zip(condition_kinds))
      {
         foreach (JsonObject one in data.objects(list))
         {
            one.follow_list("tags", old, name, $"{kind} {named(one)}", found);
         }
      }

      project.data_of(SUPPRESS).follow(SUPPRESS, old, name, $"structure {SUPPRESS}", found);
      return found;
   }

   private static string named(JsonObject one) => StructureWords.shown(one.get(Given.NAME));

   private static JsonArray live(BattleProject project, string which) => project.data_of(which).array_or_new(which);

   private static void check_there(BattleProject project, string which, string name)
   {
      if (!names(project, which).Contains(name))
      {
         throw new DocumentError($"no {noun(which)} {JsonText.repr(name)}");
      }
   }

   private static string check_name(BattleProject project, string which, string name, string? current)
   {
      string given = name.Trim();
      return !Checks.is_identifier(given)
         ? throw new DocumentError($"a {noun(which)} is a lower-case identifier (got {JsonText.repr(name)})")
         : given != current && names(project, which).Contains(given)
            ? throw new DocumentError($"there is already a {noun(which)} {JsonText.repr(given)}") : given;
   }
}
