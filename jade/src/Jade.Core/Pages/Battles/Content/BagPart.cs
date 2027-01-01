using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The bag of a test save.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BagPart(TestSavePanel panel)
{
   private readonly RowPart slots = new(panel, "bag");
   private string? pocket;
   private string? item;
   private long count = 1;

   /// <summary>The picked pocket with its items.</summary>
   public Node node(BattleProject battle, Document save)
   {
      List<PocketRow> pockets = Pockets.rows(battle);
      PocketRow? row = pockets.Find(one => one.name == pocket) ?? pockets.FirstOrDefault();

      if (row is null)
      {
         return Fields.group("Bag", new Label("The structure states no pockets."));
      }

      List<JsonObject> held = SaveBag.of(save).GetValueOrDefault(row.name) ?? [];
      List<string> items = battle.names(BattleKinds.ITEMS).Where(
         name => Inventory.fields_of(battle, name).pocket == row.name).ToList();
      item = item is not null && items.Contains(item) ? item : items.FirstOrDefault();
      count = Math.Clamp(count, 1, Math.Max(row.quantity_max, 1));
      return Fields.group(
         "Bag",
         Fields.row(Fields.choice("Pocket", pockets.Select(one => one.name), row.name, name =>
         {
            pocket = name;
            panel.refresh();
         }), new Label($"{held.Count}/{row.capacity} slots, up to {row.quantity_max} each")),
         slots.node([new TableColumn("Item"), new TableColumn("Count")],
                    held.Select(IReadOnlyList<TableCell> (one) =>
                       [Fields.shown(one.get(SaveBag.ITEM)), Fields.shown(one.get(SaveBag.COUNT))]),
                    new RowActions { more = picked => buttons(row, items, held, picked) }));
   }

   private IEnumerable<Node> buttons(PocketRow row, List<string> items, List<JsonObject> held, int? picked)
   {
      yield return Fields.choice("Item", items, item, name => item = name);
      yield return Fields.number("Count", count, 1, Math.Max(row.quantity_max, 1), number => count = number);
      yield return new Button("Put", () => panel.change("Put items",
                                                        save => SaveBag.put(save, panel.project, item!, count)))
      { enabled = item is not null };
      yield return new Button("Take", () => panel.change("Take items", save => SaveBag.take(
         save, held[picked!.Value].text(SaveBag.ITEM) ?? "", count))) { enabled = picked is not null };
   }
}
