using Jade.Core.Compilers.Overworld;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>Parts of forms the World page's tabs share.</summary>
internal static class FormParts
{
   /// <summary>A tick for each of some names.</summary>
   /// <param name="key">The row's key.</param>
   /// <param name="names">The names offered.</param>
   /// <param name="ticked">Those ticked.</param>
   /// <param name="set">Called with those ticked after a click, in the order offered.</param>
   public static Row checks(string key, IReadOnlyList<string> names, IReadOnlyCollection<string> ticked,
                            Action<IReadOnlyList<string>> set)
   {
      return new Row([.. names.Select(name => new Check(name, ticked.Contains(name), on => set(
         names.Where(n => n == name ? on : ticked.Contains(n)).ToList()))
      {
         key = $"{key} {name}",
      })])
      {
         key = key, wraps = true,
      };
   }

   /// <summary>A text field that offers names.</summary>
   public static TextField named(string? label, string? value, IReadOnlyList<string> names, Action<string> commit)
   {
      return new TextField(label, value ?? "", text => commit(text.Trim())) { suggestions = names };
   }

   /// <summary>A field for a whole number.</summary>
   public static NumberField number(string? label, object? value, int lowest, int highest, Action<int> commit)
   {
      return new NumberField(label, value is long given ? given : lowest, lowest, highest, n => commit((int)n));
   }

   /// <summary>Two fields for a cell.</summary>
   /// <param name="label">What the cell is.</param>
   /// <param name="cell">The cell shown.</param>
   /// <param name="commit">Called with the new cell.</param>
   public static Row cell(string label, Cell cell, Action<Cell> commit)
   {
      return new Row(new Label(label),
                     number(null, (long)cell.x, Rules.MIN_CELL, Rules.MAX_CELL,
                            x => commit(cell with { x = x })) with { key = "x" },
                     number(null, (long)cell.y, Rules.MIN_CELL, Rules.MAX_CELL,
                            y => commit(cell with { y = y })) with { key = "y" });
   }

   /// <summary>A list whose entries are names.</summary>
   public static EntryList list(string key, IEnumerable<ListEntry> entries, string? selected, Action<string> select)
   {
      return new EntryList(entries.ToList(), selected, select) { key = key, weight = 1 };
   }

   /// <summary>A line for a problem, or null without one.</summary>
   public static Label? problem(string? text, TextStyle style = TextStyle.Error)
   {
      return string.IsNullOrEmpty(text) ? null : new Label(text, style) { key = "problem" };
   }
}
