using Jade.Core.Compilers.Effects;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>Effect logic: reading, formatting and compiling it (the engine's tools/effect_compiler.py).</summary>
internal static class EffectProbes
{
   private const string FILE = "test.ceffect";

   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("effect.parse", request => EffectParser.parse(request.text("text")!, FILE));
      table.add("effect.format", request =>
                   EffectFormatter.format(request.child("tree") ?? EffectParser.parse(request.text("text")!, FILE)));
      table.add("effect.compile", request =>
      {
         EffectCatalog catalog = new(request.child("structure"));
         (JsonObject tree, Dictionary<object, (int line, int column)> positions) =
            EffectParser.parse_with_positions(request.text("text")!, FILE);
         EffectCompiler compiler =
            EffectCompiler.compile(tree.array("owners")!.objects(), catalog, FILE, positions);
         JsonArray messages = new(compiler.diagnostics.Select(one => (object?)$"{one.code} {one}"));

         if (compiler.errors.Count > 0)
         {
            return new JsonArray([messages, null, null]);
         }

         EffectBank bank = new(compiler);
         return new JsonArray([messages, bank.describe(), PureWriter.write(bank.points)]);
      });
      table.add("effect.point", request =>
      {
         PureHandler function = EffectCompiler.point_function(request.child("handler")!,
                                                              new EffectCatalog(request.child("structure")));
         long salt = request.integer("salt", 0);
         return function.run(request.integer("value", 0), (asks, index, subject, argument) =>
                                (salt * (index + 1) * 7919 + subject * 31 + argument * 17 + (asks ? 1 : 0)) % 211 - 40);
      });
   }
}
