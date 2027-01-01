using Jade.Core;
using Jade.Core.Battles;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Saves;

namespace Jade.Cli.Probes;

/// <summary>Test saves (the Python editor's core/inventory, storage, nursery, step_effects and save_shapes).</summary>
internal static class BattleSaveProbe
{
   private const string FILE = "/tmp/save.json";
   private const string SCHEMA = "capsule.testsave/1";

   /// <summary>Adds the probes.</summary>
   public static void add(ProbeTable table)
   {
      table.add("save.steps", steps);
      table.add("save.image", request => Convert.ToHexStringLower(TestSaveFiles.image(save_of(request),
                                                                                      open(request))));
      table.add("save.problems", request => new JsonArray(TestSaveFiles.problems(save_of(request), open(request))));
      table.add("save.report", request => SaveReport.of(open(request)) is var (text, is_over)
                   ? new JsonArray { text, is_over } : null);
      table.add("save.shapes", request => new JsonArray(SaveShapes.lines(scripts_of(request))));
      table.add("save.record", request => (long)SaveShapes.record(scripts_of(request)));
      table.add("save.create", request =>
      {
         Document made = TestSaveFiles.create(open(request), request.text("name")!);
         return new JsonArray { made.path, File.ReadAllText(made.path) };
      });
   }

   private static string scripts_of(JsonObject request)
   {
      Core.Engine.EngineFolder.use(request.text("engine"));
      return request.text("path")!;
   }

   private static BattleProject open(JsonObject request)
   {
      Core.Engine.EngineFolder.use(request.text("engine"));
      return BattleProject.open(request.text("path")!, new Workspace(), new object());
   }

   private static Document save_of(JsonObject request) => new(request.child("save")!, FILE, SCHEMA);

   private static JsonObject steps(JsonObject request)
   {
      BattleProject project = open(request);
      Document save = save_of(request);
      JsonArray results = [];

      foreach (JsonArray step in request.array("steps")!.OfType<JsonArray>())
      {
         try
         {
            save.edit("Step", () => take(save, project, step));
            results.Add(null);
         }
         catch (DocumentError error)
         {
            results.Add(error.Message);
         }
      }

      return new JsonObject { ["results"] = results, ["save"] = JsonText.format_flat(save.data) };
   }

   private static void take(Document save, BattleProject project, JsonArray step)
   {
      string? home = step.Count > 1 ? step[1] as string : null;

      switch ((string)step[0]!)
      {
         case "put": SaveBag.put(save, project, home!, number(2)); break;
         case "take": SaveBag.take(save, home!, number(2)); break;
         case "box": SaveBoxes.put(save, project, home!, number(2)); break;
         case "unbox": SaveBoxes.remove(save, number(1)); break;
         case "egg": SaveBoxes.set_egg(save, project, number(1), step[2] as long?); break;
         case "current": SaveBoxes.set_current(save, project, number(1)); break;
         case "steps": SaveSteps.set(save, project, home!, number(2)); break;
         case "leave": SaveNursery.put(save, project, home, number(2), ((string)step[3]!, number(4), number(5))); break;
         case "fetch": SaveNursery.take(save, project, home, number(2)); break;
         case "result": SaveNursery.set_result(save, project, home, step[2] as string, step[3] as long?); break;
         default: GameBlock.set(save, number(1), number(2), GameBlock.parse((string)step[3]!)); break;
      }

      long number(int at) => (long)step[at]!;
   }
}
