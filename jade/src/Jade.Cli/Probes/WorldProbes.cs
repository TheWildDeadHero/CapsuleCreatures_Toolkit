using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The world compilers (the engine's tools/map_compiler.py and those it calls).</summary>
internal static class WorldProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("world.compile",
                request => WorldDump.of(WorldCompiler.compile(request.text("path")!, options(request))));
      table.add("world.rate", request =>
      {
         (int above, int below) = EncounterCompiler.rate(request.get("value"), "here");
         return WorldDump.row(above, below);
      });
      table.add("world.factor", request => (long)EncounterCompiler.factor(request.get("value"), "here"));
   }

   private static WorldOptions options(JsonObject request)
   {
      return new WorldOptions
      {
         open = request.child("open")?.ToDictionary(entry => entry.Key, entry => (JsonObject)entry.Value!),
         only_maps = request.array("only_maps")?.OfType<string>().ToList(), scripts = request.text("scripts"),
      };
   }
}
