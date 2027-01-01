using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The flags of moves and the tags of battlers.</summary>
internal sealed class FlagsPanel : BattlePanel
{
   private const string NOTE =
      "A move flag's place is its bit in MoveData::flags; moves tick them on Content > Moves and effect code tests " +
      "them " +
      "(move.has(contact)). A tag is a bit an owner gives its holder (records' tags, `tags [...]` in .ceffect). Type " +
      "a name to rename it everywhere.";

   private readonly Dictionary<string, RowPart> parts;

   /// <summary>Makes the panel.</summary>
   public FlagsPanel(BattlePage page) : base(page)
   {
      parts = new[] { Flags.FLAGS, Flags.TAGS }.ToDictionary(which => which, which => new RowPart(this, which));
   }

   /// <inheritdoc/>
   public override string id => "flags";

   /// <inheritdoc/>
   public override string title => "Flags & Tags";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Scroll(Fields.column(
         Fields.note(NOTE), list(battle, "Move flags", Flags.FLAGS), list(battle, "Tags", Flags.TAGS),
         Fields.optional_choice("Weather suppressed by", Flags.names(battle, Flags.TAGS), Flags.suppress_tag(battle),
                                name => edit("Weather suppress tag", () => Flags.set_suppress_tag(project, name))) with
         { tip = "While a battler holding this tag is on the field the weather does not act (a weather-calming " +
                 "passive)" }));
   }

   private Group list(BattleProject battle, string heading, string which)
   {
      List<string> names = Flags.names(battle, which);
      string noun = Flags.noun(which);
      Dictionary<string, int>? counts = null;
      string used = "";

      try
      {
         counts = Flags.counts(battle, which);

         if (parts[which].picked(names.Count) is int at)
         {
            used = $"{names[at]} is used by: {Fields.listed(Flags.follow(battle, which, names[at]), "nothing")}";
         }
      }
      catch (DocumentError error)
      {
         used = $"Uses unknown while a source does not parse ({error.Message})";
      }

      int most = Flags.most(which);
      return Fields.group(heading,
         new Label($"{names.Count}/{most} {which}", names.Count > most ? TextStyle.Error : TextStyle.Muted),
         parts[which].node(
            [new TableColumn("#"), new TableColumn("Name", CellKind.Text), new TableColumn("Uses")],
            names.Select(IReadOnlyList<TableCell> (name, i) =>
               [Fields.shown((long)i), name, counts is null ? "?"
                : Fields.shown((long)counts.GetValueOrDefault(name))]),
            new RowActions
            {
               commit = (row, _, text) => edit($"Rename {noun}",
                                               () => Flags.rename(project, which, names[row], text.Trim())),
               add_text = "Add...",
               add = () => ask_name($"Add {noun}", "", name =>
                                    edit($"Add {noun}", () => Flags.add(project, which, name)),
                                    "Name (a lower-case identifier):"),
               remove = row => edit($"Remove {noun}", () => Flags.remove(project, which, names[row])),
               move = (row, by) => edit($"Move {noun}", () => Flags.move(project, which, names[row], by)),
            }),
         Fields.note(used));
   }
}
