using Jade.Core.Battles.Structure;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>What a list of texts needs to know of its entry.</summary>
internal sealed record TextsActions
{
   /// <summary>Gives a slot a text or a message key, or takes it out (null).</summary>
   public required Action<string, string?, bool> set { get; init; }

   /// <summary>What is wrong with a text, or null.</summary>
   public required Func<string, string?> problem { get; init; }

   /// <summary>The engine messages a slot may show.</summary>
   public IReadOnlyList<string> messages { get; init; } = [];

   /// <summary>Whether the slots are the ones listed.</summary>
   public bool is_fixed { get; init; }

   /// <summary>The slots to offer for a new text.</summary>
   public IReadOnlyList<string> offers { get; init; } = [];
}

/// <summary>The texts of an entry: a slot, its text or its engine message, and what is wrong with it.</summary>
/// <param name="panel">The panel they are on.</param>
/// <param name="key">The table's key.</param>
internal sealed class TextsPart(BattlePanel panel, string key)
{
   private const string TEXT = "text";
   private const string MESSAGE = "engine message";
   private const string NEW_TEXT = "{user}";
   private const int KIND_COLUMN = 1;

   private readonly RowPart rows = new(panel, key);

   /// <summary>Makes the table.</summary>
   public Node node(IReadOnlyList<(string slot, object? text)> texts, TextsActions actions)
   {
      return rows.node(
         [
            new TableColumn("Slot"), new TableColumn("Kind", CellKind.Choice) { options = [TEXT, MESSAGE] },
            new TableColumn("Text", CellKind.Text), new TableColumn("Check"),
         ],
         texts.Select(one => cells(one.slot, one.text, actions)),
         new RowActions
         {
            commit = (row, column, text) => change(texts[row].slot, texts[row].text, column, text, actions),
            add_text = "Add text...", add = actions.is_fixed ? null : () => add(texts, actions),
            remove = row => actions.set(texts[row].slot, null, false),
            more = row => row is int at && texts[at].text is JsonObject && actions.messages.Count > 0
               ? [new Button("Message...", () => panel.ask_one("Engine message", "Message:", actions.messages,
                                                                name => actions.set(texts[at].slot, name, true)))] : [],
         });
   }

   private static IReadOnlyList<TableCell> cells(string slot, object? value, TextsActions actions)
   {
      string? message = (value as JsonObject)?.text(Conditions.MESSAGE);
      string? problem = value is string text ? actions.problem(text) : null;
      return
      [
         slot, new TableCell(value is JsonObject ? MESSAGE : TEXT) { enabled = !actions.is_fixed },
         new TableCell(message ?? value as string ?? "") { enabled = value is not JsonObject },
         new TableCell(problem ?? (value is null ? Fields.NONE : value is JsonObject ? MESSAGE : "fine"))
         { style = problem is null ? TextStyle.Muted : TextStyle.Error, tip = problem },
      ];
   }

   private void change(string slot, object? now, int column, string text, TextsActions actions)
   {
      if (column != KIND_COLUMN)
      {
         actions.set(slot, text.Trim().Length > 0 ? text : null, false);
      }
      else if (text == MESSAGE && now is not JsonObject)
      {
         if (actions.messages.Count == 0)
         {
            panel.report("The battle data gives no engine message.");
            return;
         }

         actions.set(slot, actions.messages[0], true);
      }
      else if (text == TEXT && now is JsonObject)
      {
         actions.set(slot, NEW_TEXT, false);
      }
   }

   private void add(IReadOnlyList<(string slot, object? text)> texts, TextsActions actions)
   {
      const string OTHER = "(another name)";
      List<string> free = actions.offers.Where(slot => texts.All(one => one.slot != slot)).ToList();
      panel.ask_one("Add text", "Slot:", [.. free, OTHER], slot =>
      {
         if (slot == OTHER)
         {
            panel.ask_name("Add text", "", name => actions.set(name, NEW_TEXT, false), "Slot:");
         }
         else
         {
            actions.set(slot, NEW_TEXT, false);
         }
      });
   }
}
