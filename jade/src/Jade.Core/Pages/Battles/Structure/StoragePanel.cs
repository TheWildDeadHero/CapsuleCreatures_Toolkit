using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The storage boxes for creatures that aren't in the party.</summary>
internal sealed class StoragePanel : BattlePanel
{
   private const string NOTE =
      "A recruit with a full party goes to the storage boxes (the current box first); the script statements " +
      "deposit_box, withdraw_box, count_boxed and open_boxes move creatures between the party and the boxes. Saved " +
      "games keep every slot: changing the boxes or the record layout makes older saves another game's.";

   private const long MOST = 4096;

   private readonly RowPart boxes;

   /// <summary>Makes the panel.</summary>
   public StoragePanel(BattlePage page) : base(page) => boxes = new RowPart(this, "boxes");

   /// <inheritdoc/>
   public override string id => "storage";

   /// <inheritdoc/>
   public override string title => "Storage";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      bool is_stated = Storage.is_stated(battle);
      (long count, long size) = Storage.sizes(battle);
      (string save, bool is_too_large) = SaveReport.of(battle);
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         new Label(is_stated ? $"{count} storage boxes."
                      : "No storage boxes: a recruit with a full party has no room."),
         Fields.row(new Button("Enable", () => edit("Enable storage", () => Storage.enable(project)))
                    { enabled = !is_stated, tip = "Give the structure storage boxes" },
                    new Button("Disable", () => edit("Disable storage", () => Storage.disable(project)))
                    { enabled = is_stated, tip = "Take the storage boxes out" }),
         is_stated ? form(battle, count, size) : null,
         new Label(save, is_too_large ? TextStyle.Error : TextStyle.Muted) { key = "save" }));
   }

   private Column form(BattleProject battle, long count, long size)
   {
      string? pattern = Storage.pattern(battle);
      (string budget, bool is_over) = Storage.budget(battle);
      List<string> names = Storage.names(battle);
      return Fields.column(
         Fields.row(size_field("Boxes", Storage.COUNT, count), size_field("Slots per box", Storage.SIZE, size),
                    new TextField("Names", pattern ?? "",
                                  text => edit("Storage names", () => Storage.set_pattern(project, text.Trim())))
                    {
                       tip = $"One name for every box, {StorageCompiler.NUMBER} the box number",
                       placeholder = pattern is null ? "every box has its own name" : "",
                    }),
         boxes.node(
            [new TableColumn("#"), new TableColumn("Name", CellKind.Text), new TableColumn("First slot"),
             new TableColumn("Slots")],
            names.Select(IReadOnlyList<TableCell> (name, i) =>
               [Fields.shown((long)i), name, Fields.shown(i * size), Fields.shown(size)]),
            new RowActions
            {
               commit = (row, _, text) => edit("Rename box", () => Storage.rename(project, row, text.Trim())),
            }),
         new Label(budget, is_over ? TextStyle.Error : TextStyle.Muted));
   }

   private NumberField size_field(string label, string key, long value)
   {
      return Fields.number(label, value, 1, MOST, given => edit($"Storage {key}",
                                                                () => Storage.set(project, key, given)));
   }
}
