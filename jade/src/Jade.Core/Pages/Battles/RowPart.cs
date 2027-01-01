using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>What the rows of a table can do.</summary>
internal sealed record RowActions
{
   /// <summary>Takes what is typed or chosen in a cell: row, column, text.</summary>
   public Action<int, int, string>? commit { get; init; }

   /// <summary>Adds a row.</summary>
   public Action? add { get; init; }

   /// <summary>What the button that adds a row says.</summary>
   public string add_text { get; init; } = "Add";

   /// <summary>Why no row can be added, or null.</summary>
   public string? full { get; init; }

   /// <summary>Removes a row.</summary>
   public Action<int>? remove { get; init; }

   /// <summary>Moves a row up or down.</summary>
   public Action<int, int>? move { get; init; }

   /// <summary>More buttons, given the picked row.</summary>
   public Func<int?, IEnumerable<Node>>? more { get; init; }
}

/// <summary>A table with a picked row and the buttons that change it.</summary>
/// <param name="panel">The panel it is on.</param>
/// <param name="key">What names it on the panel.</param>
internal sealed class RowPart(BattlePanel panel, string key)
{
   private const double ROW_HEIGHT = 30;
   private const int FEWEST_ROWS = 3;
   private const int MOST_ROWS = 10;
   private int row;

   /// <summary>The picked row, or null without rows.</summary>
   public int? picked(int count) => count == 0 ? null : Math.Clamp(row, 0, count - 1);

   /// <summary>Picks a row.</summary>
   public void pick(int index) => row = index;

   /// <summary>The table with its buttons.</summary>
   public Node node(IReadOnlyList<TableColumn> columns, IEnumerable<IReadOnlyList<TableCell>> rows, RowActions actions)
   {
      List<IReadOnlyList<TableCell>> all = rows.ToList();
      int? now = picked(all.Count);
      int shown = Math.Clamp(all.Count, FEWEST_ROWS, MOST_ROWS) + 1;
      return new Column(
         new Table(columns, all)
         {
            key = key, selected_row = now ?? -1, height = shown * ROW_HEIGHT, commit = actions.commit,
            select = (index, _) =>
            {
               row = index;
               panel.refresh();
            },
         },
         buttons(now, all.Count, actions)) { key = key + " rows" };
   }

   private Row? buttons(int? now, int count, RowActions actions)
   {
      List<Node> made = [];

      if (actions.add is Action add)
      {
         made.Add(new Button(actions.add_text, () =>
         {
            row = count;
            add();
         }) { enabled = actions.full is null, tip = actions.full });
      }

      if (actions.remove is Action<int> remove)
      {
         made.Add(new Button("Remove", () => remove(now!.Value)) { enabled = now is not null });
      }

      if (actions.move is Action<int, int> move)
      {
         made.Add(new Button("Up", () => shift(now!.Value, -1)) { enabled = now > 0 });
         made.Add(new Button("Down", () => shift(now!.Value, 1)) { enabled = now < count - 1 });

         void shift(int from, int by)
         {
            row = from + by;
            move(from, by);
         }
      }

      made.AddRange(actions.more?.Invoke(now) ?? []);
      return made.Count > 0 ? new Row([.. made]) { wraps = true } : null;
   }
}
