using Jade.Core;
using Jade.Core.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>Editing battles step by step (the Python editor's core/battle and core/structure).</summary>
internal static class BattleSteps
{
   private static readonly Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> steps = all();

   /// <summary>Adds the probe.</summary>
   public static void add(ProbeTable table)
   {
      table.add("battle.steps", request => run(request.text("path")!, request.array("steps")!));
   }

   private static JsonObject run(string path, JsonArray given)
   {
      BattleProject project = BattleProject.open(path, new Workspace(), new object());
      JsonArray results = [];

      foreach (JsonArray step in given.OfType<JsonArray>())
      {
         results.Add(taken(project, new BattleStepArguments(step)));
      }

      return new JsonObject
      {
         ["results"] = results, ["battle"] = ordered(project.battle.data),
         ["structure"] = ordered(project.structure.data),
         ["ruleset"] = ordered(project.ruleset.data),
         ["effects"] = new JsonObject(project.effects.Select(one => KeyValuePair.Create(
            one.Key, (object?)one.Value.data["text"]))),
      };
   }

   private static object? taken(BattleProject project, BattleStepArguments step)
   {
      object? result = null;

      try
      {
         project.edit(step.name, () => result = steps[step.name](project, step));
         return !step.name.StartsWith("battle.", StringComparison.Ordinal) ? null : result switch
         {
            int number => (long)number, List<string> list => new JsonArray(list), _ => result,
         };
      }
      catch (DocumentError error)
      {
         return new JsonObject { ["refused"] = error.Message };
      }
      catch (Core.Compilers.ManifestError error)
      {
         return new JsonObject { ["refused"] = error.Message };
      }
   }

   // JSON as text: the order of the keys counts too.
   private static string ordered(JsonObject data)
   {
      return JsonText.format_flat(data.array("items")?.Count == 0
                                  ? new JsonObject(data.Where(one => one.Key != "items"))
                                     : data);
   }

   private static Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> all()
   {
      Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> made = [];
      BattleContentSteps.add(made);
      BattleRuleSteps.add(made);
      BattlePlaceSteps.add(made);
      BattleRecordSteps.add(made);
      BattleCombineSteps.add(made);
      return made;
   }

   /// <summary>Does a step as one edit.</summary>
   /// <returns>What it gives: a number, texts or nothing.</returns>
   public static object? result(BattleProject project, JsonArray step)
   {
      BattleStepArguments given = new(step);
      object? result = null;
      project.edit(given.name, () => result = steps[given.name](project, given));
      return result switch
      {
         int number => (long)number, List<string> list => new JsonArray(list), _ => null,
      };
   }

   /// <summary>A step without a result.</summary>
   public static Func<BattleProject, BattleStepArguments, object?> plain(Action<BattleProject,
                                                                         BattleStepArguments> step)
   {
      return (project, given) =>
      {
         step(project, given);
         return null;
      };
   }
}
