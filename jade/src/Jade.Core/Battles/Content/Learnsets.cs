using Jade.Core.Battles.Structure;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>The moves a species learns by level and by being taught.</summary>
internal static class Learnsets
{
   public const string KEY = "learnset";
   public const string TEACHABLE = "teachable";
   private const int ENTRY_LENGTH = 2;

   /// <summary>The levels and moves of a learnset.</summary>
   public static List<(long level, string move)> of(JsonObject species)
   {
      return (species.array(KEY) ?? []).OfType<JsonArray>()
         .Where(one => one is [long, string]).Select(one => ((long)one[0]!, (string)one[1]!)).ToList();
   }

   /// <summary>Lets a species learn a move at a level.</summary>
   public static void learn(BattleProject project, string species, long level, string move)
   {
      check_move(project, move);
      LevelRules.check(project, level);
      JsonObject one = BattleEntries.entry(project, BattleKinds.SPECIES, species);

      if (of(one).Contains((level, move)))
      {
         throw new DocumentError($"{species} already learns {move} at {level}");
      }

      JsonArray list = one.array_or_new(KEY);
      list.Add(new JsonArray([level, move]));
      List<object?> sorted = list.OrderBy(entry => entry is JsonArray { Count: ENTRY_LENGTH } row && row[0] is long at
                                                      ? at : 0).ToList();
      list.Clear();
      list.AddRange(sorted);
   }

   /// <summary>Takes a move at a level out of a learnset.</summary>
   /// <returns>How many entries went.</returns>
   public static int forget(BattleProject project, string species, string move, long? level = null)
   {
      JsonArray? list = BattleEntries.entry(project, BattleKinds.SPECIES, species).array(KEY);
      return list?.RemoveAll(entry => entry is JsonArray { Count: ENTRY_LENGTH } row && row[1] as string == move &&
                                      (level is null || Equals(row[0], level))) ?? 0;
   }

   /// <summary>The moves a species can be taught, or null where nothing is said.</summary>
   public static List<string>? teachable(BattleProject project, string species)
   {
      JsonObject one = BattleEntries.entry(project, BattleKinds.SPECIES, species);
      return one.array(TEACHABLE) is null ? null : one.texts(TEACHABLE);
   }

   /// <summary>Lets a species be taught a move, or no longer.</summary>
   public static void set_teachable(BattleProject project, string species, string move, bool is_on)
   {
      check_move(project, move);
      JsonObject one = BattleEntries.entry(project, BattleKinds.SPECIES, species);
      List<string> given = one.texts(TEACHABLE);

      if (is_on == given.Contains(move))
      {
         return;
      }

      given = is_on ? [.. given, move] : given.Where(name => name != move).ToList();
      one.put(TEACHABLE, given.Count > 0 ? new JsonArray(given) : null);
   }

   private static void check_move(BattleProject project, string move)
   {
      if (!project.names(BattleKinds.MOVES).Contains(move))
      {
         throw new DocumentError($"no move {JsonText.repr(move)}");
      }
   }
}
