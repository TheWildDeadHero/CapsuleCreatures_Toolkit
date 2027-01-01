using Jade.Core.Compilers.Sequences;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The sequence compiler (the engine's tools/sequence_compiler.py).</summary>
internal static class SequenceProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("sequences.compile", request =>
      {
         CompiledSequence made = SequenceCompiler.compile(
            request.child("manifest")!, null, AssetProbes.page_of(request));
         JsonObject usage = [];

         foreach ((string op, int count) in made.usage())
         {
            usage[op] = (long)count;
         }

         return new JsonObject
         {
            ["source"] = SequenceSource.write(made), ["warnings"] = new JsonArray(made.warnings),
            ["bytes"] = (long)made.rom_bytes, ["usage"] = usage,
         };
      });
   }
}
