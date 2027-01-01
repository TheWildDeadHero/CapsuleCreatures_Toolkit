using Jade.Core.Bestiaries;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>A tab of the Bestiary panel.</summary>
/// <param name="panel">The panel it is on.</param>
/// <param name="id">Its name in the program.</param>
/// <param name="title">Its title.</param>
internal abstract class BestiaryTab(BestiaryPanel panel, string id, string title)
{
   private const double DETAIL_SHARE = 3;

   /// <summary>Its name in the program.</summary>
   public string id { get; } = id;

   /// <summary>Its title.</summary>
   public string title { get; } = title;

   /// <summary>The panel it is on.</summary>
   protected BestiaryPanel panel { get; } = panel;

   /// <summary>What it shows of a bestiary.</summary>
   public abstract Node view(Bestiary bestiary);

   /// <summary>Called when it is hidden.</summary>
   public virtual void stop()
   {
   }

   /// <summary>The name chosen in a list: the one before if it is still there, else the first.</summary>
   protected static string? choice_of(string? before, IReadOnlyList<string> names)
   {
      return before is not null && names.Contains(before) ? before : names.FirstOrDefault();
   }

   /// <summary>The entries as a list shows them: the key and the species.</summary>
   protected static IEnumerable<ListEntry> entry_list(Bestiary bestiary)
   {
      return bestiary.entries.Select(entry => (key: entry.text("key") ?? "", species: entry.text("species")))
                             .Select(e => new ListEntry(e.key, e.key + in_brackets(e.species)));
   }

   /// <summary>A species after an entry's key.</summary>
   protected static string in_brackets(string? species) => string.IsNullOrEmpty(species) ? "" : $"  ({species})";

   /// <summary>A name's value as a table or field shows it.</summary>
   protected static string text_of(JsonObject from, string key)
   {
      return from.get(key) is object value ? Compilers.Overworld.Rules.text_of(value) : "";
   }

   /// <summary>Two panes: a list and what belongs to the chosen one.</summary>
   protected static Split panes(Node list, Node detail, double detail_share = DETAIL_SHARE)
   {
      return new Split(true, list with { weight = 1 }, detail with { weight = detail_share }) { weight = 1 };
   }

   /// <summary>Buttons that move the chosen one.</summary>
   protected static IEnumerable<Button> movers(string key, Action<int> move, string? up = null, string? down = null)
   {
      return
      [
         new Button("Up", () => move(-1)) { key = $"{key} up", tip = up },
         new Button("Down", () => move(1)) { key = $"{key} down", tip = down },
      ];
   }

   /// <summary>Asks for a name; null when cancelled or empty.</summary>
   protected async Task<string?> ask(string title, string label, string start = "")
   {
      return (await panel.host.ask_text(title, label, start))?.Trim() is { Length: > 0 } name ? name : null;
   }

   /// <summary>Changes the chosen one, or says what is missing.</summary>
   /// <param name="action">What the button does.</param>
   /// <param name="missing">What has to be chosen.</param>
   /// <param name="chosen">The name chosen, or null.</param>
   /// <param name="change">The change.</param>
   protected bool change_chosen(string action, string missing, string? chosen, Action<Bestiary, string> change)
   {
      if (chosen is null)
      {
         panel.explain_missing(action, missing);
         return false;
      }

      return panel.change(action, bestiary => change(bestiary, chosen));
   }
}

/// <summary>What is typed for one part of the bestiary before it is applied; it starts anew when the part changes.
/// </summary>
/// <typeparam name="T">What is typed.</typeparam>
internal sealed class Draft<T> where T : class
{
   private string? source;
   private T? typed;

   /// <summary>What is typed for a part.</summary>
   /// <param name="name">Which part it is.</param>
   /// <param name="part">The part as the file has it.</param>
   /// <param name="start">Makes the draft that says the same as the part.</param>
   public T of(string? name, object? part, Func<T> start)
   {
      string now = $"{name}|{(part is null ? "" : JsonText.format_flat(part))}";

      if (typed is null || source != now)
      {
         (source, typed) = (now, start());
      }

      return typed;
   }

   /// <summary>Starts anew.</summary>
   public void drop() => typed = null;
}
