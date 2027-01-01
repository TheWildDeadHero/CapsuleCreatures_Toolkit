using Jade.Core.Assets.Extensions;
using Jade.Core.Compilers.Extensions;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Assets.Extensions.Editors;

namespace Jade.Cli.Probes;

/// <summary>Commands of virtual machines (the Python editor's core/vm_ext).</summary>
internal static class VmExtensionProbe
{
   /// <summary>Adds the probe.</summary>
   public static void add(ProbeTable table)
   {
      table.add("vm.load", request =>
      {
         EngineFolder.use(request.text("engine"));
         VmExtensions made = VmExtensions.load(paths(request, "manifests"), paths(request, "usage"),
                                               request.text("sizes"));
         return new JsonObject
         {
            ["errors"] = new JsonArray(made.errors), ["warnings"] = new JsonArray(made.warnings),
            ["report"] = made.report(), ["rows"] = new JsonArray(made.rows.Select(row)),
            ["summary"] = new JsonArray(made.summary().Select(one => new JsonArray
            {
               one.table, (long)one.ops, (long)one.generic, (long)one.aliases, (long)one.alias_percent,
               (long)one.natives,
               (long)one.proven, (long?)one.unused,
            })),
            ["filtered"] = new JsonArray(VmExtensions.filters.Values.Select(object? (kinds) => (long)made.filtered(
               null, kinds, request.text("text") ?? "").Count)),
         };
      });
   }

   private static List<string> paths(JsonObject request, string key) => request.array(key)!.OfType<string>().ToList();

   private static JsonArray row(VmRow one)
   {
      VmOp op = one.op;
      return
      [
         one.manifest.key, (long)op.id, op.name, op.kind, one.manifest.name, op.owner, op.tier, op.waits,
         (long?)op.size,
         op.symbol, op.reason, new JsonArray(op.operands.Select(part => $"{part.name}: {part.type}")),
         new JsonArray(op.steps.Select(VmSteps.text_of)), op.parity, new JsonArray(op.glitch), one.uses, one.bytes,
         one.implemented, one.milestone, one.owner_bytes, string.Join('\n', VmExtPanel.lines(one)),
      ];
   }
}
