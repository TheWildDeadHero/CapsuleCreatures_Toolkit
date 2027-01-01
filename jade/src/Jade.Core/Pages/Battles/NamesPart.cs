using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>A list of names in an order: adding one of some, removing and moving.</summary>
/// <param name="panel">The panel it is on.</param>
/// <param name="noun">What a name stands for.</param>
internal sealed class NamesPart(BattlePanel panel, string noun)
{
   private const double ROW_HEIGHT = 26;
   private const int FEWEST_ROWS = 2;
   private const int MOST_ROWS = 8;
   private string? picked;

   /// <summary>What a name's line shows; null: the name.</summary>
   public Func<string, string>? line { get; init; }

   /// <summary>Most names.</summary>
   public int most { get; init; } = int.MaxValue;

   /// <summary>Whether the order can be changed.</summary>
   public bool is_ordered { get; init; } = true;

   /// <summary>The list with its buttons.</summary>
   /// <param name="title">What stands above it, or null.</param>
   /// <param name="names">The names.</param>
   /// <param name="offers">What can be added.</param>
   /// <param name="set">Takes the changed list.</param>
   public Node node(string? title, IReadOnlyList<string> names, IEnumerable<string> offers, Action<List<string>> set)
   {
      List<string> others = offers.Except(names).ToList();
      picked = picked is not null && names.Contains(picked) ? picked : names.FirstOrDefault();
      int at = picked is null ? -1 : names.ToList().IndexOf(picked);
      return new Column(
         title is null ? null : new Label(title),
         new EntryList(names.Distinct().Select(name => new ListEntry(name, line?.Invoke(name) ?? name)).ToList(),
                       picked,
                       name =>
                       {
                          picked = name;
                          panel.refresh();
                       })
         { key = noun + " names", height = ROW_HEIGHT * Math.Clamp(names.Count, FEWEST_ROWS, MOST_ROWS) },
         new Row(
            new Button("Add...", () => panel.ask_one($"Add {noun}", $"{noun}:", others, name =>
            {
               picked = name;
               set([.. names, name]);
            })) { enabled = others.Count > 0 && names.Count < most },
            new Button("Remove", () => set(names.Where((_, i) => i != at).ToList())) { enabled = at >= 0 },
            is_ordered ? new Button("Up", () => set(moved(names, at, -1))) { enabled = at > 0 } : null,
            is_ordered ? new Button("Down", () => set(moved(names, at, 1))) { enabled = at >= 0
                                                                             && at < names.Count - 1 }
               : null) { wraps = true }) { key = noun };
   }

   private static List<string> moved(IReadOnlyList<string> names, int at, int by)
   {
      List<string> all = [.. names];
      (all[at], all[at + by]) = (all[at + by], all[at]);
      return all;
   }
}
