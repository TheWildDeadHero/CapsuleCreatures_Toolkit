using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>Battles: compiling them (the engine's tools/battle_compiler.py).</summary>
internal static class BattleProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      BattleSteps.add(table);
      BattlePageProbe.add(table);
      BattlePreviewProbe.add(table);
      BattleLogicProbe.add(table);
      BattleBenchProbe.add(table);
      BattleSaveProbe.add(table);
      VmExtensionProbe.add(table);
      table.add("battle.compile", request =>
      {
         BattleInfo battle = compile(request);
         string ids = BattleWriter.write_ids(battle);
         return new JsonArray([BattleWriter.write(battle), ids]);
      });
   }

   /// <summary>Compiles the battle a request is about.</summary>
   /// <param name="request">Its path, and files that say something else than on the disk.</param>
   public static BattleInfo compile(JsonObject request)
   {
      BattleOptions options = new()
      {
         sources = request.child("sources"), platform = request.text("platform"), scripts = request.text("scripts"),
      };
      return BattleCompiler.compile(request.text("path")!, options);
   }
}
