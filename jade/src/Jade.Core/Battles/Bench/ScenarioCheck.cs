using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using static Jade.Core.Battles.Bench.ScenarioWords;

namespace Jade.Core.Battles.Bench;

/// <summary>Checks a bench scenario.</summary>
internal static class ScenarioCheck
{
   private const string MEMBER_SLOT = "passive_slot";

   /// <summary>What is wrong with a scenario, on its own and with the names of a battle.</summary>
   public static List<string> problems(JsonObject scenario, BattleProject? project = null)
   {
      List<string> found = new ScenarioShape().check(scenario);

      if (found.Count > 0 || project is null)
      {
         return found;
      }

      if (project.compile().battle is BattleInfo battle)
      {
         found = new ScenarioNameCheck(battle).check(scenario);
      }

      foreach ((string where, string text) in unknown_names(scenario, project))
      {
         if (!found.Any(one => one == where || one.StartsWith(where + ".", StringComparison.Ordinal) ||
                               one.StartsWith(where + ":", StringComparison.Ordinal)))
         {
            found.Add($"{where}: {text}");
         }
      }

      return [.. found, .. slot_problems(scenario, project)];
   }

   private static List<(string where, string text)> unknown_names(JsonObject scenario, BattleProject project)
   {
      OrderedDictionary<string, List<string>> lists = Logic.LogicNames.lists(project);
      return ScenarioFiles.names_in(scenario).Where(one => !known(one.list).Contains(one.name))
         .Select(one => (one.where, $"unknown {ScenarioFiles.LISTS[one.list]} {Checks.quote(one.name)}")).ToList();

      List<string> known(string list) => list is "resources" or "volatiles" or "stages" or "ai_profiles"
         ? lists.GetValueOrDefault(list) ?? [] : project.names(list);
   }

   private static IEnumerable<string> slot_problems(JsonObject scenario, BattleProject project)
   {
      List<string> names = PassiveSlots.names(project);
      int top = names.Count - 1;

      foreach ((int i, object? party) in (scenario.array(PARTIES) ?? []).Index())
      {
         foreach ((int m, object? member) in ((party as JsonObject)?.array(MEMBERS) ?? []).Index())
         {
            if ((member as JsonObject)?.get(MEMBER_SLOT) is long slot && (slot < 0 || slot > top))
            {
               yield return $"{PARTIES}[{i}].{MEMBERS}[{m}].{MEMBER_SLOT}: 0 to {top} (the passive slots " +
                            $"{string.Join(", ", names)})";
            }
         }
      }
   }
}
