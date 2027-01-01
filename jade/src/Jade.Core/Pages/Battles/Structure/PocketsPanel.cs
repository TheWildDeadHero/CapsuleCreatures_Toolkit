using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The pockets of the bag.</summary>
internal sealed class PocketsPanel : BattlePanel
{
   private const string NOTE =
      "The bag is the pockets one after another: each holds as many distinct items as its slots, up to its most of " +
      "one " +
      "item each. An item names its pocket on Content > Items (an item without one cannot go into the bag). Saved " +
      "games keep their bag by slot: changing the pockets makes older saves another game's.";

   private const int NAME_COLUMN = 1;

   private static readonly OrderedDictionary<int, string> keys = new()
   {
      [2] = Pockets.LABEL, [3] = Pockets.CAPACITY, [4] = Pockets.QUANTITY, [5] = Pockets.SORT,
   };

   private readonly RowPart table;

   /// <summary>Makes the panel.</summary>
   public PocketsPanel(BattlePage page) : base(page) => table = new RowPart(this, "pockets");

   /// <inheritdoc/>
   public override string id => "pockets";

   /// <inheritdoc/>
   public override string title => "Pockets";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<PocketRow> rows = Pockets.rows(battle);
      (string budget, bool is_over) = Pockets.budget(battle);
      PocketRow? now = table.picked(rows.Count) is int at ? rows[at] : null;
      return new Scroll(Fields.column(
         Fields.note(NOTE), new Label(budget, is_over ? TextStyle.Error : TextStyle.Muted),
         table.node(
            [
               new TableColumn("#"), new TableColumn("Name", CellKind.Text), new TableColumn("Label", CellKind.Text),
               new TableColumn("Slots", CellKind.Text), new TableColumn("Most of one", CellKind.Text),
               new TableColumn("Sort", CellKind.Choice) { options = InventoryCompiler.SORT_RULES },
               new TableColumn("First slot"), new TableColumn("Items"),
            ],
            rows.Select(IReadOnlyList<TableCell> (one, i) =>
            [
               Fields.shown((long)i), one.name, one.label, Fields.shown(one.capacity), Fields.shown(one.quantity_max),
               one.sort, Fields.shown(one.first), Fields.shown((long)one.items),
            ]),
            new RowActions
            {
               commit = (row, column, text) => change(rows[row].name, column, text.Trim()), add_text = "Add...",
               add = () => ask_name("Add pocket", "", name => edit("Add pocket", () => Pockets.add(project, name)),
                                    "Name (a lower-case identifier):"),
               remove = row => edit("Remove pocket", () => Pockets.remove(project, rows[row].name)),
               move = (row, by) => edit("Move pocket", () => Pockets.move(project, rows[row].name, by)),
               more = _ => [mover(rows, now)],
            }),
         now is null ? null
            : Fields.note($"{now.name} holds: {Fields.listed(Pockets.users(battle, now.name), "no item")}")));
   }

   private Button mover(List<PocketRow> rows, PocketRow? now)
   {
      const string OUT = "(no pocket)";
      return new Button("Move items...", () => ask_one(
         "Move items", "To:", [.. rows.Where(one => one != now).Select(one => one.name), OUT],
         to => edit("Move items", () => Pockets.move_items(project, now!.name, to == OUT ? null : to))))
      {
         enabled = now?.items > 0,
      };
   }

   private void change(string name, int column, string text)
   {
      if (column == NAME_COLUMN)
      {
         edit("Rename pocket", () => Pockets.rename(project, name, text));
      }
      else if (keys[column] is Pockets.LABEL or Pockets.SORT)
      {
         edit($"Pocket {keys[column]}", () => Pockets.set(project, name, keys[column], text));
      }
      else if (Fields.typed(text) is long value)
      {
         edit($"Pocket {keys[column]}", () => Pockets.set(project, name, keys[column], value));
      }
      else
      {
         report($"{keys[column]}: a whole number (got {text})");
      }
   }
}
