using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What a stat gets that the sending game doesn't have.</summary>
internal sealed class TransferDefaultsPart(BattlePanel panel)
{
   private const int FIRST_ROLE = 2;

   /// <summary>Makes the table.</summary>
   public Node node(BattleProject battle)
   {
      List<TransferDefaultRow> rows = RecordTransfer.defaults(battle);
      List<string> roles = RecordTransfer.per_stat_roles(battle);
      return Fields.column(
         Fields.note("A stat the sending game lacks. Grey: the engine's 0. Type a value; empty a cell to drop it."),
         new Table([new TableColumn("Stat"), .. roles.Prepend("All").Select(role =>
                                                                            new TableColumn(role, CellKind.Text))],
                   rows.Select(cells).ToList())
         {
            key = "transfer defaults", commit = (row, column, text) =>
            {
               string? role = column < FIRST_ROLE ? null : roles[column - FIRST_ROLE];
               long? value = Fields.typed(text);

               if (value is null or < 0 && text.Trim().Length > 0)
               {
                  panel.report("Transfer defaults are whole numbers.");
               }
               else
               {
                  panel.edit("Transfer default",
                             () => RecordTransfer.set_default(panel.project, rows[row].stat, value, role));
               }
            },
         });
   }

   private static IReadOnlyList<TableCell> cells(TransferDefaultRow row)
   {
      List<long> values = row.values.Values.ToList();
      string all = row.is_given && row.is_uniform && values.Count > 0 ? Fields.shown(values[0]) : "";
      TextStyle style = row.is_given ? TextStyle.Normal : TextStyle.Muted;
      return [row.stat, .. values.Select(value => Fields.shown(value)).Prepend(all)
                                 .Select(text => new TableCell(text) { style = style })];
   }
}

/// <summary>The derived roles of a creature, as the engine reads and writes them.</summary>
internal sealed class DerivedPart(BattlePanel panel)
{
   private readonly RecordValues values = new(panel, "derived");

   /// <summary>Makes the fields and the table.</summary>
   public Node node(BattleProject battle)
   {
      Node fields = values.node(battle);
      List<DerivedRow> rows = [];
      string text = "record_value(): what the engine reads (unstored and not-held roles are computed on read); " +
                    "rederive(): what it writes into a stored derived role.";
      bool is_fine = true;

      try
      {
         rows = RecordPreview.derived(battle, values.picked_species, values.values(battle));
      }
      catch (DocumentError error)
      {
         (text, is_fine) = (error.Message, false);
      }

      return new Split(true, fields, Fields.column(
         Fields.table(["#", "Role", "Read as", "record_value()", "rederive() writes"], rows.Select(
            IReadOnlyList<string> (row) => [Fields.shown((long)row.index), row.role, row.state,
                                            RecordPreview.text_of(row.value), RecordPreview.text_of(row.rederived)])),
         new Label(text, is_fine ? TextStyle.Muted : TextStyle.Error)));
   }
}

/// <summary>A creature that another game sends to this one.</summary>
internal sealed class TransferPart(BattlePanel panel)
{
   private readonly RecordValues values = new(panel, "transfer");
   private string sender = "";
   private bool is_run;

   /// <summary>Makes the fields and, once asked for, what arrived.</summary>
   public Node node(BattleProject battle)
   {
      return new Split(true,
         Fields.column(
            Fields.row(new TextField("Sent by", sender, text => set(text.Trim()))
                       { placeholder = "this battle data (its own record, canonical form)" },
                       new Button("Browse...", () => panel.start(browse)) { tip = "Another game's battle.json" }),
            values.node(battle),
            new Button("Import", () =>
            {
               is_run = true;
               panel.refresh();
            }) { tip = "Export the record from the sender, import it here" }),
         is_run ? result(battle) : new Label(""));
   }

   private Node result(BattleProject battle)
   {
      try
      {
         SentRecord sent = RecordPreview.transfer(battle, values.picked_species, values.values(battle),
                                                  sender.Length > 0 ? sender : null);
         return Fields.column(
            Fields.table(["Role", "Value", "From"], sent.record.Select(IReadOnlyList<string> (one) =>
            [
               one.Key, RecordPreview.text_of(one.Value),
               sent.rederived.Contains(one.Key) ? "re-derived"
                  : sent.made.received.Contains(one.Key) ? "the record" : "receiver default",
            ])),
            new Label($"{sent.bytes} transfer bytes; flags: {Fields.listed(sent.made.flags)}; re-derived: " +
                      Fields.listed(sent.rederived)));
      }
      catch (DocumentError error)
      {
         return new Label(error.Message, TextStyle.Error);
      }
   }

   private async Task browse()
   {
      if (await panel.host.open_file(new FileQuestion("Sending battle data", ".json")) is string path)
      {
         set(path);
      }
   }

   private void set(string path)
   {
      sender = path;
      panel.refresh();
   }
}
