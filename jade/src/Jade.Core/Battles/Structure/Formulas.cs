using System.Text.RegularExpressions;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The ruleset's formulas: the stats', the engine's slots and the named ones.</summary>
internal static class Formulas
{
   public const string OF_STATS = "stat_formulas";
   public const string OTHERS = "formulas";
   public const string EXPRESSION = "expr";
   public const string RANGE = "range";
   public const string ARGUMENTS = "args";
   private const string PIPELINES = "pipelines";

   public static List<string> of_stats(BattleProject project) => section(project, OF_STATS).Keys.ToList();

   /// <summary>The formulas with arguments, which pipelines, costs and stages can call.</summary>
   public static List<string> named(BattleProject project)
   {
      JsonObject formulas = section(project, OTHERS);
      return formulas.Keys.Where(name => formulas.child(name)?.ContainsKey(ARGUMENTS) == true).ToList();
   }

   public static List<string>? arguments_of(BattleProject project, string name)
   {
      return section(project, OTHERS).child(name)?.get(ARGUMENTS) switch
      {
         JsonArray list => list.OfType<string>().ToList(), JsonObject ranges => ranges.Keys.ToList(), _ => null,
      };
   }

   /// <summary>Every formula: the engine's slots, the named ones, the stats'.</summary>
   public static List<string> all(BattleProject project)
   {
      return [.. PipelineContracts.FORMULA_SLOTS.Keys, .. named(project), .. of_stats(project)];
   }

   /// <summary>What a formula is given.</summary>
   public static IReadOnlyList<string> inputs_of(BattleProject project, string name)
   {
      return PipelineContracts.FORMULA_SLOTS.TryGetValue(name, out IReadOnlyList<string>? slot) ? slot
         : named(project).Contains(name) ? arguments_of(project, name) ?? []
         : of_stats(project).Contains(name) ? PipelineContracts.STAT_INPUTS : [];
   }

   public static JsonObject entry(BattleProject project, string name)
   {
      return section(project, of_stats(project).Contains(name) ? OF_STATS : OTHERS).child(name) ?? [];
   }

   public static void set(BattleProject project, string name, string? expression = null, long? low = null,
                          long? high = null, IReadOnlyList<string>? arguments = null)
   {
      foreach (string argument in arguments ?? [])
      {
         if (Expressions.name_problem(argument) is string problem)
         {
            throw new DocumentError($"{name}: {problem}");
         }
      }

      bool of_stat = of_stats(project).Contains(name);
      bool is_named = !of_stat && !PipelineContracts.FORMULA_SLOTS.ContainsKey(name);

      if (arguments is not null && !is_named)
      {
         throw new DocumentError($"{name}: only a named formula takes arguments (its inputs are the engine's)");
      }

      if (is_named && !Compilers.Battles.Checks.is_identifier(name))
      {
         throw new DocumentError($"{JsonText.repr(name)}: a formula name is a lower-case identifier");
      }

      JsonObject all = project.ruleset.data.child_or_new(of_stat ? OF_STATS : OTHERS);

      if (!all.ContainsKey(name))
      {
         all[name] = new JsonObject { [EXPRESSION] = "0", [RANGE] = new JsonArray([0L, 0L]) };
      }

      JsonObject formula = all.child_or_new(name);

      if (is_named && !formula.ContainsKey(ARGUMENTS))
      {
         formula[ARGUMENTS] = new JsonArray();
      }

      if (arguments is not null)
      {
         formula[ARGUMENTS] = new JsonArray(arguments);
      }

      if (expression is not null)
      {
         formula[EXPRESSION] = expression;
      }

      JsonArray range = [.. formula.array(RANGE) ?? new JsonArray([0L, 0L])];
      range[0] = low ?? range[0];
      range[1] = high ?? range[1];
      formula[RANGE] = range;
   }

   /// <summary>What calls a named formula: pipelines, formulas, resources, costs and the training.</summary>
   public static List<string> users(BattleProject project, string name)
   {
      Regex call = new($@"\b{Regex.Escape(name)}\s*\(", RegexOptions.CultureInvariant);
      List<string> found = [];
      JsonObject pipelines = section(project, PIPELINES);

      foreach (string pipeline in pipelines.Keys)
      {
         foreach ((int i, object? step) in (pipelines.array(pipeline) ?? []).Index())
         {
            if (step is JsonObject one && call.IsMatch(
                   StructureWords.shown(one.get(EXPRESSION, "")) + " " + StructureWords.shown(one.get("span", ""))))
            {
               found.Add($"pipeline {pipeline} step {i}");
            }
         }
      }

      JsonObject formulas = section(project, OTHERS);
      found.AddRange(formulas.Keys.Where(other => other != name && formulas.child(other) is JsonObject formula &&
                                                  call.IsMatch(StructureWords.shown(formula.get(EXPRESSION, ""))))
                             .Select(other => $"formula {other}"));
      JsonObject data = project.merged();

      foreach (JsonObject one in data.objects("resources"))
      {
         found.AddRange(new[] { "max", "regen" }.Where(key => one.text(key) == name)
                           .Select(key => $"resource {StructureWords.shown(one.get(Given.NAME))} {key}"));
      }

      foreach (JsonObject one in data.objects(BattleKinds.MOVES))
      {
         found.AddRange((one.child("cost") ?? []).Where(cost => cost.Value as string == name)
                           .Select(cost => $"move {StructureWords.shown(one.get(Given.NAME))} cost {cost.Key}"));
      }

      if (data.child("training")?.text("gain") == name)
      {
         found.Add("training gain");
      }

      return found;
   }

   public static void remove(BattleProject project, string name)
   {
      if (!named(project).Contains(name))
      {
         throw new DocumentError($"no named formula {JsonText.repr(name)} (named formulas: " +
                                 $"{NamedList.or_none(named(project))})");
      }

      if (users(project, name) is { Count: > 0 } found)
      {
         throw new DocumentError($"formula {JsonText.repr(name)} is still called by: " +
                                 string.Join(", ", found.Take(Given.SHOWN_USERS)));
      }

      section(project, OTHERS).Remove(name);
   }

   private static JsonObject section(BattleProject project, string key) => project.ruleset.data.child(key) ?? [];
}
