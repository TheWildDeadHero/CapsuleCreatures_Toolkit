using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Saves;

namespace Jade.Cli.Probes;

/// <summary>The probes of the game's block in a test save.</summary>
internal static class SaveProbes
{
   private static readonly Dictionary<string, EditOperation> edits = new()
   {
      ["set"] = (save, a) => EditRun.nothing(
         () => GameBlock.set(save, (long)a[0]!, (long)a[1]!, GameBlock.parse(EditRun.text(a, 2)))),
      ["set_bytes"] = (save, a) => EditRun.nothing(
         () => GameBlock.set_bytes(save, (int)(long)a[0]!, GameBlock.parse(EditRun.text(a, 1)))),
      ["clear"] = (save, _) => EditRun.nothing(() => GameBlock.clear(save)),
      ["damage"] = (save, a) => EditRun.nothing(() => save.data["game"] = a[0]),
      ["take"] = (save, a) => EditRun.nothing(() => GameBlock.take(save, EditRun.text(a, 0))),
      ["image"] = (save, a) => Convert.ToHexStringLower(
         GameBlock.with_block(Convert.FromHexString(EditRun.text(a, 0)), save)),
      ["shown"] = (save, _) => new JsonArray
      {
         new JsonArray(GameBlock.check(save)), GameBlock.describe(save), new JsonArray(GameBlock.hex_rows(save)),
      },
   };

   public static void add(ProbeTable table) => table.add("saves.game_block", request => EditRun.run(request, edits));
}
