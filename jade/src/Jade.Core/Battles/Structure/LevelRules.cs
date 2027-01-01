using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;

namespace Jade.Core.Battles.Structure;

/// <summary>The highest level and rank of the battle's rules.</summary>
internal static class LevelRules
{
   private const string RULES = "rules";

   /// <summary>The highest level.</summary>
   public static long most(BattleProject project)
   {
      return rule(project, "level_max", RulesCompiler.DEFAULT_LEVEL_MAX, RulesCompiler.MIN_LEVEL_MAX,
                  RulesCompiler.MAX_LEVEL_MAX);
   }

   /// <summary>The highest rank.</summary>
   public static long most_rank(BattleProject project)
   {
      return rule(project, "rank_max", RulesCompiler.DEFAULT_RANK_MAX, 0, Checks.U8_MAX);
   }

   /// <summary>Refuses a level the battle doesn't have.</summary>
   public static void check(BattleProject project, long level, string what = "level")
   {
      long highest = most(project);

      if (level < 1 || level > highest)
      {
         throw new DocumentError($"{what}: 1 to {highest} (rules.level_max), got {level}");
      }
   }

   private static long rule(BattleProject project, string key, long usual, long lowest, long highest)
   {
      long value = project.data_of(RULES).child(RULES)?.integer(key, usual) ?? usual;
      return value >= lowest && value <= highest ? value : usual;
   }
}
