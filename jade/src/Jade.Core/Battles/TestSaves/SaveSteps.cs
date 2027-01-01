using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.TestSaves;

/// <summary>The steps a test save counted towards each step effect. Changes work inside <see cref="Document.edit"/>.
/// </summary>
internal static class SaveSteps
{
   private const string COUNTERS = "step_counters";

   /// <summary>The stated counters.</summary>
   public static Dictionary<string, long> of(Document save)
   {
      return (save.data.child(COUNTERS) ?? []).Where(one => one.Value is long)
         .ToDictionary(one => one.Key, one => (long)one.Value!);
   }

   /// <summary>The script variables that keep the counters, with their values.</summary>
   public static Dictionary<string, long> variables(Document save)
   {
      return of(save).ToDictionary(one => FieldCompiler.STEP_VARIABLE + one.Key, one => one.Value);
   }

   /// <summary>Sets a counter.</summary>
   /// <exception cref="DocumentError">There is no such step effect, or it never counts that far.</exception>
   public static void set(Document save, BattleProject project, string name, long steps)
   {
      List<StepEffectRow> rows = StepEffects.rows(project);
      StepEffectRow row = rows.Find(one => one.name == name) ??
                          throw new DocumentError($"no step effect {Checks.quote(name)} (step effects: " +
                                                  $"{Checks.listed(rows.Select(one => one.name))})");
      long most = Math.Max(row.every, 1) - 1;

      if (steps < 0 || steps > most)
      {
         throw new DocumentError($"{name} counts 0 to {most} steps (got {steps})");
      }

      JsonObject counters = save.data.child(COUNTERS) ?? [];
      counters.put(name, steps == 0 ? null : steps);
      save.data.put(COUNTERS, counters.Count > 0 ? counters : null);
   }

   /// <summary>What doesn't fit the battle.</summary>
   public static IEnumerable<string> problems(Document save, BattleProject project)
   {
      Dictionary<string, long> every = StepEffects.rows(project).ToDictionary(one => one.name, one => one.every);

      foreach ((string name, long steps) in of(save))
      {
         if (!every.TryGetValue(name, out long most))
         {
            yield return $"step counter of an unknown step effect {Checks.quote(name)}";
         }
         else if (steps < 0 || steps >= Math.Max(most, 1))
         {
            yield return $"step counter {name}: {steps} (0-{Math.Max(most, 1) - 1})";
         }
      }
   }
}
