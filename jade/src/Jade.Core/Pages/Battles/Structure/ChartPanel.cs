using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The tiers of the type chart, how they combine, and the chart.</summary>
internal sealed class ChartPanel : BattlePanel
{
   private const string FIRST_X1 = "(the first x1 tier)";
   private const int NAME_COLUMN = 0;
   private const int KIND_COLUMN = 1;
   private const int Q8_COLUMN = 2;
   private const int MESSAGE_COLUMN = 5;
   private const int SHADE_COLUMN = 6;

   private readonly RowPart tiers;
   private readonly ChartGrid chart;

   /// <summary>Makes the panel.</summary>
   public ChartPanel(BattlePage page) : base(page)
   {
      tiers = new RowPart(this, "tiers");
      chart = new ChartGrid(this);
   }

   /// <inheritdoc/>
   public override string id => "chart";

   /// <inheritdoc/>
   public override string title => "Tiers & Chart";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<TierRow> rows = Chart.tiers(battle);
      return new Split(false, new Scroll(Fields.column(
         Fields.note("A tier scales (Q8 factor, 256 = x1) or is decisive (zero: no effect; ko). The first decisive " +
                     "tier of a defender's types ends the matchup; the scaling ones combine as the combine mode says " +
                     "(exponent needs powers of two)."),
         table(battle, rows), options(battle))), new Column(
         Fields.note("Matchups: rows attack, columns defend."), chart.node(battle)) { weight = 1 });
   }

   private Node table(BattleProject battle, List<TierRow> rows)
   {
      List<string> messages = [Fields.NONE, .. Chart.message_keys(battle)];
      return tiers.node(
         [
            new TableColumn("Name", CellKind.Text),
            new TableColumn("Kind", CellKind.Choice) { options = [Chart.SCALE, .. Chart.DECISIVE_KINDS] },
            new TableColumn("Q8", CellKind.Text), new TableColumn("Factor"), new TableColumn("Exponent"),
            new TableColumn("Message", CellKind.Choice) { options = messages }, new TableColumn("Shade", CellKind.Text),
            new TableColumn("Cells"), new TableColumn("Default"),
         ],
         rows.Select(IReadOnlyList<TableCell> (one) =>
         [
            one.name ?? "", one.kind, new TableCell(Fields.shown(one.q8)) { enabled = one.kind == Chart.SCALE },
            one.factor is double factor ? $"x{Fields.shown(factor)}" : "", Fields.shown((long?)one.exponent),
            new TableCell(one.message ?? Fields.NONE) { enabled = one.kind != Chart.SCALE },
            new TableCell(one.shade ?? "")
            {
               background = ChartGrid.shade_of(one),
               tip = one.shade is null ? "The default shade (type #rrggbb to choose one)" : null,
            },
            Fields.shown((long)one.uses), one.is_default ? "yes" : "",
         ]),
         new RowActions
         {
            commit = (row, column, text) => change(rows[row].name!, column, text.Trim()),
            add_text = "Add...",
            add = () => ask_name("Add tier", "", name => edit("Add tier", () => Chart.add_tier(project, name))),
            remove = row => remove(rows[row]),
            move = (row, by) => edit("Move tier", () => Chart.move_tier(project, rows[row].name!, by)),
         });
   }

   private void change(string name, int column, string text)
   {
      switch (column)
      {
         case NAME_COLUMN:
            edit("Rename tier", () => Chart.rename_tier(project, name, text));
            break;
         case KIND_COLUMN:
            edit("Tier decisive", () => Chart.set_decisive(project, name, text == Chart.SCALE ? null : text));
            break;
         case Q8_COLUMN when Fields.typed(text) is long q8:
            edit("Tier q8", () => Chart.set_q8(project, name, q8));
            break;
         case Q8_COLUMN:
            report("Q8 is a whole number (256 = x1).");
            break;
         case MESSAGE_COLUMN:
            edit("Tier message", () => Chart.set_tier_message(project, name, text == Fields.NONE ? null : text));
            break;
         case SHADE_COLUMN:
            edit("Tier shade", () => Chart.set_shade(project, name, text.Length > 0 ? text : null));
            break;
      }
   }

   private void remove(TierRow tier)
   {
      if (tier.uses == 0 && !tier.is_default)
      {
         edit("Remove tier", () => Chart.remove_tier(project, tier.name!));
         return;
      }

      List<string> others = Chart.tier_names(project).Where(one => one != tier.name).ToList();
      ask_one("Remove tier", $"Cells naming {tier.name} take:", others,
              other => edit("Remove tier", () => Chart.remove_tier(project, tier.name!, other)));
   }

   private Row options(BattleProject battle)
   {
      ChartOptions now = Chart.options(battle);
      List<string> messages = Chart.message_keys(battle);
      return Fields.row(
         Fields.choice("Combine", ChartCompiler.COMBINE_MODES, now.combine, mode => set(Chart.COMBINE, mode)),
         Fields.optional_choice("Default tier", Chart.tier_names(battle), now.is_default_given ? now.usual : null,
                                tier => set(Chart.DEFAULT, tier), FIRST_X1),
         Fields.optional_choice("Above x1 says", messages, now.above, message => set(Chart.ABOVE, message)),
         Fields.optional_choice("Below x1 says", messages, now.below, message => set(Chart.BELOW, message)),
         Fields.number($"{word("type", true)} per species", now.types_per_species, 1, Chart.MAX_TYPES,
                       count => set(Chart.TYPES_PER_SPECIES, count)),
         Fields.number($"Added {word("type", true)}", now.added_types, 0, Chart.MAX_TYPES,
                       count => set(Chart.ADDED_TYPES, count)));
   }

   private void set(string key, object? value) => edit("Chart setting", () => Chart.set_option(project, key, value));
}
