using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>Works out the ruleset's formulas.</summary>
internal static class FormulaRuns
{
   /// <summary>Every formula as the compiler sees it, or what is wrong with the ruleset.</summary>
   public static (List<Formula> formulas, string? problem) report(BattleProject project)
   {
      try
      {
         Ruleset rules = compiled(project);
         return ([.. rules.formulas.Values, .. rules.stat_formulas.Values], null);
      }
      catch (ManifestError error)
      {
         return ([], error.Message);
      }
   }

   /// <summary>The formula a compiler's message is about, or null.</summary>
   public static string? named_in(string? problem, IEnumerable<string> names)
   {
      return problem is null ? null : names.OrderByDescending(name => name.Length).FirstOrDefault(name =>
         problem.Contains($": {name}:", StringComparison.Ordinal)
            || problem.Contains($"formulas.{name}", StringComparison.Ordinal));
   }

   /// <summary>A formula's inputs with the range the ruleset gives each, or null.</summary>
   public static List<(string name, Bounds? range)> inputs_of(BattleProject project, string name)
   {
      JsonObject ranges = project.ruleset.data.child("inputs") ?? [];
      return Formulas.inputs_of(project, name).Select(input => (input, Given.is_pair(ranges.get(input), out long low,
                                                                                     out long high)
         ? new Bounds(low, high) : (Bounds?)null)).ToList();
   }

   /// <summary>The value of a formula.</summary>
   public static long run(BattleProject project, string name, IReadOnlyDictionary<string, long> values)
   {
      try
      {
         Ruleset rules = compiled(project);
         Formula formula = rules.formulas.GetValueOrDefault(name) ?? rules.stat_formulas.GetValueOrDefault(name) ??
                           throw new DocumentError($"unknown formula {JsonText.repr(name)}");
         List<string> missing = formula.inputs.Where(input => !values.ContainsKey(input)).ToList();
         return missing.Count == 0 ? formula.run(values)
            : throw new DocumentError($"{name} needs {string.Join(", ", missing)}");
      }
      catch (ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   private static Ruleset compiled(BattleProject project)
   {
      return RulesetCompiler.load(Manifests.strip(project.ruleset.data), Path.GetFileName(project.ruleset.path));
   }
}
