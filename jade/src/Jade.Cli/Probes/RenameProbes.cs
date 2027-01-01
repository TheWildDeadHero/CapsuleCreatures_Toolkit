using Jade.Core.Battles;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Scripts;

namespace Jade.Cli.Probes;

/// <summary>Renames in a game whose scripts and battle data are open together, saved once at the end.</summary>
internal static class RenameProbes
{
   private const string SCRIPT_RENAME = "scripts.rename";
   private const string ENTRY_RENAME = "battle.rename_entry";

   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table) => table.add("renames.run", run);

   private static JsonArray run(JsonObject request)
   {
      Workspace workspace = new();
      ScriptProject scripts = ScriptProject.open(request.text("scripts")!, workspace, new object());
      BattleProject battle = BattleProject.open(request.text("battle")!, workspace, new object());
      JsonArray results = [];
      List<Document> starts = [];

      foreach (JsonArray step in request.array("steps")!.OfType<JsonArray>())
      {
         Dictionary<Document, int> before = workspace.documents.ToDictionary(one => one, one => one.revision);
         results.Add(taken(scripts, battle, step));

         if (workspace.documents.FirstOrDefault(one => before.TryGetValue(one, out int revision)
                                                   ? one.revision != revision : one.dirty) is Document changed)
         {
            starts.Add(changed);
         }
      }

      if (request.get("undo") is true)
      {
         // One undo takes back a rename in every file, whichever of them it is asked in.
         starts.Reverse<Document>().ToList().ForEach(one => one.undo());
      }

      workspace.save_all();
      return results;
   }

   private static object? taken(ScriptProject scripts, BattleProject battle, JsonArray step)
   {
      try
      {
         return (string)step[0]! == SCRIPT_RENAME ? (long)scripts.rename((string)step[1]!, (string)step[2]!)
            : BattleSteps.result(battle, step) is var result && (result is JsonArray || step[0] is ENTRY_RENAME)
               ? result : null;
      }
      catch (Exception error) when (error is DocumentError or ManifestError)
      {
         return new JsonObject { ["refused"] = error.Message };
      }
   }
}
