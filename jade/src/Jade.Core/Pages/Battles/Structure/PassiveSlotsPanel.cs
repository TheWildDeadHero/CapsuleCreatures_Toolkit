using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The passive slots of a species.</summary>
internal sealed class PassiveSlotsPanel : BattlePanel
{
   private const int NAME_COLUMN = 1;

   private const string NOTE =
      "A species names one passive per slot (Content > Species); a party member names the slot its creature has " +
      "(Content > " +
      "Parties). The generation list's passive_selector entry rolls one of the rolled slots; an unrolled slot is one " +
      "only data or logic gives (a hidden passive). Type a name to rename it.";

   private readonly RowPart table;

   /// <summary>Makes the panel.</summary>
   public PassiveSlotsPanel(BattlePage page) : base(page) => table = new RowPart(this, "passive slots");

   /// <inheritdoc/>
   public override string id => "passive_slots";

   /// <inheritdoc/>
   public override string title => "Passive slots";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<PassiveSlotRow> rows = PassiveSlots.rows(battle);
      string? now = table.picked(rows.Count) is int at ? rows[at].name : null;
      return new Scroll(Fields.column(
         Fields.note(NOTE), Fields.note(PassiveSlots.budget(battle)),
         PassiveSlots.is_stated(battle) ? null : Fields.note("The structure states no slots: the engine's one."),
         table.node(
            [
               new TableColumn("#"), new TableColumn("Name", CellKind.Text),
               new TableColumn("Rolled", CellKind.Check) { tip = "the generation list may roll this slot" },
               new TableColumn(word("species", true)), new TableColumn("Members"),
            ],
            rows.Select(IReadOnlyList<TableCell> (one) =>
            [
               Fields.shown((long)one.index), one.name, Fields.ticked(one.is_rolled), Fields.shown((long)one.species),
               Fields.shown((long)one.members),
            ]),
            new RowActions
            {
               commit = (row, column, text) =>
               {
                  if (column == NAME_COLUMN)
                  {
                     edit("Rename passive slot", () => PassiveSlots.rename(project, rows[row].name, text));
                  }
                  else
                  {
                     edit("Passive slot rolled", () => PassiveSlots.set_rolled(project, rows[row].name,
                                                                               text == Fields.TICKED));
                  }
               },
               add_text = "Add...",
               add = () => ask_name("Add passive slot", "", name => edit(
                  "Add passive slot", () => PassiveSlots.add(project, name)), "Name (a lower-case identifier):"),
               remove = row => warned("Remove", rows[row].name, null,
                                      () => PassiveSlots.remove(project, rows[row].name)),
               move = (row, by) => warned("Move", rows[row].name, by,
                                          () => PassiveSlots.move(project, rows[row].name, by)),
            }),
         now is null ? null
            : Fields.note($"{now} is used by: {Fields.listed(PassiveSlots.users(battle, now), "nothing")}")));
   }

   private void warned(string what, string name, int? by, Action change)
   {
      start(async () =>
      {
         if (PassiveSlots.saved_records_warning(project, name, by) is not string warning ||
             await host.confirm($"{what} passive slot", $"{warning}\n\n{what} it anyway?", what))
         {
            edit($"{what} passive slot", change);
         }
      });
   }
}
