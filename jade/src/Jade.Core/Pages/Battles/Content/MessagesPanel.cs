using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>What the battle says.</summary>
internal sealed class MessagesPanel : ContentPanel
{
   private const int KEY_COLUMN = 1;
   private const int TEXT_COLUMN = 4;
   private const string ABSENT = "-";

   private const string NOTE =
      "The engine says its required messages; an optional one is said only where the data names it (add it to give " +
      "its " +
      "text). A message of the battle's own (a lower-case key) comes after the engine's: effect logic says it (say " +
      "KEY), " +
      "tiers and condition texts name it. Type a text to set it; type a key of the battle's own to rename it (its " +
      "uses follow).";

   private string? selected;

   /// <summary>Makes the panel.</summary>
   public MessagesPanel(BattlePage page) : base(page)
   {
   }

   /// <inheritdoc/>
   public override string id => "messages";

   /// <inheritdoc/>
   public override string title => "Messages";

   /// <summary>Picks a message.</summary>
   public void pick(string key)
   {
      selected = key;
      refresh();
   }

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<MessageRow> rows = Messages.rows(battle);
      int own = BattleMessages.game_messages(Messages.given(battle)).Count;
      int at = Math.Max(0, rows.FindIndex(one => one.key == selected));
      MessageRow? now = rows.ElementAtOrDefault(at);
      return new Column(
         Fields.note(NOTE),
         new Label($"{own} of at most {Messages.MOST} messages of the battle's own",
                   own <= Messages.MOST ? TextStyle.Muted : TextStyle.Error),
         new Table(
            [
               new TableColumn("Id"), new TableColumn("Key", CellKind.Text), new TableColumn("Kind"),
               new TableColumn("Takes"), new TableColumn("Text", CellKind.Text), new TableColumn("Engine says"),
            ],
            rows.Select(row => cells(battle, row)).ToList())
         {
            key = "messages", weight = 1, selected_row = at,
            commit = (row, column, text) => change(rows[row], column, text),
            select = (row, _) => pick(rows[row].key),
         },
         buttons(battle, now),
         now is null ? null : new Label(uses(battle, now), TextStyle.Muted) { selectable = true });
   }

   private static List<TableCell> cells(BattleProject battle, MessageRow row)
   {
      TextStyle style = row.text is null ? TextStyle.Muted : TextStyle.Normal;
      string? problem = row.text is null ? null : Messages.text_problem(battle, row.key, row.text);
      return
      [
         cell(row.id is int id ? Fields.shown((long)id) : ABSENT),
         cell(row.key) with { enabled = row.kind == Messages.GAME },
         cell(row.kind), cell(string.Join(' ', row.arguments.Select(one => $"{{{one}}}"))),
         cell(row.text ?? ABSENT) with { enabled = row.text is not null },
         new TableCell(problem ?? "") { style = TextStyle.Error, tip = problem },
      ];

      TableCell cell(string text) => new(text) { style = style };
   }

   private void change(MessageRow row, int column, string text)
   {
      if (column == TEXT_COLUMN && text != row.text)
      {
         edit("Set message", () => Messages.set_text(project, row.key, text));
      }
      else if (column == KEY_COLUMN && text.Trim().Length > 0 && text.Trim() != row.key)
      {
         rename(row.key, text.Trim());
      }
   }

   private void rename(string old, string name)
   {
      if (edit("Rename message", () => Messages.rename(project, old, name)))
      {
         pick(name);
      }
   }

   private Row buttons(BattleProject battle, MessageRow? now)
   {
      return Fields.row(
         new Button("Add message...", () => ask_name("Add message", "", key => add(key),
                                                    "Key (a lower-case identifier):"))
         {
            tip = "Declare a message of the battle's own (a lower-case key; the next message id)",
         },
         new Button("Add optional...", () => ask_one("Add message", "Message:", Messages.absent(project), add))
         {
            enabled = Messages.absent(battle).Count > 0, tip = "Give an optional engine message its text",
         },
         new Button("Remove", () => edit("Remove message", () => Messages.remove(project, now!.key)))
         {
            enabled = now?.is_given == true && now.kind != Messages.REQUIRED,
            tip = "Remove the selected message (not a required one, nor one still named)",
         },
         new Button("Rename...", () => ask_name("Rename message", now!.key, name => rename(now.key, name), "New key:"))
         {
            enabled = now?.is_given == true && now.kind == Messages.GAME,
            tip = "Rename the selected message of the battle's own; its uses follow",
         });

      void add(string key)
      {
         if (edit("Add message", () => Messages.add(project, key)))
         {
            pick(key);
         }
      }
   }

   private static string uses(BattleProject battle, MessageRow row)
   {
      string said = row.kind == Messages.REQUIRED ? "the engine says it"
         : row.kind == Messages.OPTIONAL ? "the engine says it where the data names it"
         : "a message of the battle's own";

      try
      {
         List<string> users = Messages.users(battle, row.key);
         return $"{row.key} ({said}) is named by: " +
                (users.Count > 0 ? string.Join(", ", users) : "nothing in the data or logic");
      }
      catch (DocumentError error)
      {
         return $"{row.key}: {error.Message}";
      }
   }
}
