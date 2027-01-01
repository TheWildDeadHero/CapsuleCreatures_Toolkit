using System.Globalization;
using Jade.Core.Battles.Structure;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>Controls for the values of battle data.</summary>
internal static class Fields
{
   /// <summary>What a list shows for nothing.</summary>
   public const string NONE = "(none)";

   /// <summary>What a ticked cell of a table holds.</summary>
   public const string TICKED = "true";

   /// <summary>The text of a cell to tick.</summary>
   public static string ticked(bool value) => value ? TICKED : "false";

   /// <summary>Names in a sentence, or what stands for none.</summary>
   public static string listed(IReadOnlyCollection<string> names, string none = "none")
   {
      return names.Count > 0 ? string.Join(", ", names) : none;
   }

   /// <summary>A remark.</summary>
   public static Label note(string text) => new(text, TextStyle.Muted);

   /// <summary>A line that is fine, or what is wrong.</summary>
   public static Label verdict(string? problem, string fine = "Compiles.")
   {
      return new Label(problem ?? fine, problem is null ? TextStyle.Muted : TextStyle.Error) { selectable = true };
   }

   /// <summary>A text; an empty field gives null.</summary>
   public static TextField text(string? label, object? value, Action<string?> set)
   {
      return new TextField(label, value is null ? "" : StructureWords.shown(value),
                           given => set(given.Trim().Length > 0 ? given : null));
   }

   /// <summary>An expression or a condition.</summary>
   /// <param name="label">Its label.</param>
   /// <param name="value">Its text or number.</param>
   /// <param name="set">Gets the new text; empty for none.</param>
   /// <param name="words">The words it may use.</param>
   /// <param name="problem">What is wrong with it.</param>
   public static TextField expression(string? label, object? value, Action<string> set,
                                      IReadOnlyList<string>? words = null, string? problem = null)
   {
      return new TextField(label, value is null ? "" : StructureWords.shown(value), given => set(given.Trim()))
      {
         mono = true, suggestions = words ?? [], problem = problem,
      };
   }

   /// <summary>A whole number.</summary>
   public static NumberField number(string? label, object? value, long low, long high, Action<long> set)
   {
      return new NumberField(label, of(value), low, high, given => set((long)given));
   }

   /// <summary>A whole number that can be left out.</summary>
   public static NumberField optional(string? label, object? value, long low, long high, Action<long?> set,
                                      string? usual = null)
   {
      return new NumberField(label, of(value), low, high, given => set((long)given))
      {
         clear = () => set(null), placeholder = usual,
      };
   }

   /// <summary>One of some names. A value that is none of them is shown too.</summary>
   public static Choice choice(string? label, IEnumerable<string> names, string? value, Action<string> set)
   {
      List<string> all = names.ToList();

      if (value is not null && !all.Contains(value))
      {
         all.Add(value);
      }

      return Choice.of(label, all, value, set);
   }

   /// <summary>One of some names, or none.</summary>
   public static Choice optional_choice(string? label, IEnumerable<string> names, string? value, Action<string?> set,
                                        string none = NONE)
   {
      return choice(label, names.Prepend(none), value ?? none, given => set(given == none ? null : given));
   }

   /// <summary>Names of which some are ticked.</summary>
   public static Node ticks(string label, IEnumerable<string> names, IReadOnlyList<string> ticked,
                            Action<List<string>> set)
   {
      const double ROW_HEIGHT = 26;
      const int MOST_ROWS = 7;
      List<string> all = names.Concat(ticked).Distinct().ToList();
      return new Column(new Label(label), new EntryList(
         all.Select(name => new ListEntry(name, name) { ticked = ticked.Contains(name) }).ToList(), null, _ => { })
      {
         key = label, height = ROW_HEIGHT * Math.Clamp(all.Count, 1, MOST_ROWS),
         tick = (name, is_on) => set(all.Where(one => one == name ? is_on : ticked.Contains(one)).ToList()),
      });
   }

   /// <summary>Names in a line, with commas between.</summary>
   public static TextField names(string label, IEnumerable<string> value, Action<List<string>> set)
   {
      return new TextField(label, string.Join(", ", value), text => set(Asked.names(text)));
   }

   /// <summary>Sections below each other.</summary>
   public static Column column(params IEnumerable<Node?> parts) => new([.. parts]);

   /// <summary>Fields beside each other, going on in the next line where there is no room.</summary>
   public static Row row(params IEnumerable<Node?> parts) => new([.. parts]) { wraps = true };

   /// <summary>A titled box of parts below each other.</summary>
   public static Group group(string title, params IEnumerable<Node?> parts) =>
      new(title, column(parts)) { key = title };

   /// <summary>A table that only shows.</summary>
   public static Table table(IEnumerable<string> columns, IEnumerable<IReadOnlyList<string>> rows)
   {
      return new Table(columns.Select(title => new TableColumn(title)).ToList(),
                       rows.Select(IReadOnlyList<TableCell> (row) => row.Select(text => new TableCell(text)).ToList())
                          .ToList());
   }

   /// <summary>A text for a number, or empty.</summary>
   public static string shown(object? value) => value is null ? "" : StructureWords.shown(value);

   /// <summary>A number typed in a table; null when it is none.</summary>
   public static long? typed(string text)
   {
      return long.TryParse(text.Trim(), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out long number)
         ? number : null;
   }

   private static double? of(object? value) => value switch { long number => number, double number => number,
                                                             _ => null };
}
