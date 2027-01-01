using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The stats every creature has.</summary>
internal sealed class StatsPanel : BattlePanel
{
   private const string NOTE =
      "A stat's position is its record and engine index. Exactly one stat is the pool (hit points) and one the order " +
      "stat (turn order, escape); at most one is the odds stat (the effect_odds pipeline's user_stat / target_stat). " +
      "A renamed stat keeps its old name as its transfer key, so creatures moved between games still match. Stage " +
      "gives the stat a stage (its range and table: Structure > Stages).";

   private static readonly string[] text_keys = [Given.NAME, Stats.LABEL, Stats.SHORT, Stats.FORMULA];
   private readonly RowPart stats;

   /// <summary>Makes the panel.</summary>
   public StatsPanel(BattlePage page) : base(page) => stats = new RowPart(this, "stats");

   /// <inheritdoc/>
   public override string id => "stats";

   /// <inheritdoc/>
   public override string title => "Stats";

   /// <inheritdoc/>
   public override string shown_title => page.project is null ? title : word("stat", true);

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<StatRow> rows = Stats.rows(battle);
      List<string> targets = battle.targets();
      string budget = string.Join(", ", targets.Select(target => $"{rows.Count}/{Stats.most([target])} {target}"));
      return new Scroll(Fields.column([
         Fields.note(NOTE), new Label($"{word("stat", true)} per target: {budget}"),
         .. Stats.limit_problems(battle, targets).Select(one => new Label(one, TextStyle.Error)),
         table(battle, rows)]));
   }

   private Node table(BattleProject battle, List<StatRow> rows)
   {
      List<string> formulas = Formulas.of_stats(battle);
      string noun = word("stat");
      int first_flag = text_keys.Length;
      int transfer = first_flag + Stats.FLAGS.Count;
      return stats.node(
         [
            new TableColumn("Name", CellKind.Text), new TableColumn("Label", CellKind.Text),
            new TableColumn("Short", CellKind.Text),
            new TableColumn("Formula", CellKind.Choice)
            {
               options = formulas.Concat(rows.Select(one => one.formula).OfType<string>()).Distinct().ToList(),
            },
            .. Stats.FLAGS.Select(flag => new TableColumn(char.ToUpperInvariant(flag[0]) + flag[1..], CellKind.Check)),
            new TableColumn("Transfer key", CellKind.Text) { tip = "The default: the stat's name" },
            new TableColumn("Stage #"),
         ],
         rows.Select(IReadOnlyList<TableCell> (one) =>
         [
            one.name, one.label, one.shorter ?? "", one.formula ?? "",
            .. Stats.FLAGS.Select(flag => new TableCell(Fields.ticked(flag_of(one, flag)))),
            one.transfer, Fields.shown((long?)one.stage_index),
         ]),
         new RowActions
         {
            commit = (row, column, text) =>
            {
               string name = rows[row].name;

               if (column >= first_flag && column < transfer)
               {
                  string flag = Stats.FLAGS[column - first_flag];
                  edit($"Stat {flag}", () => Stats.set_flag(project, name, flag, text == Fields.TICKED));
               }
               else
               {
                  set(name, column == transfer ? Stats.TRANSFER : text_keys[column], text.Trim());
               }
            },
            add_text = "Add...",
            add = () => ask_name($"Add {noun}", "", name => edit($"Add {noun}", () => Stats.add(project, name)),
                                 "Name (lower-case):"),
            remove = row => edit($"Remove {noun}", () => Stats.remove(project, rows[row].name)),
            move = (row, by) => edit($"Move {noun}", () => Stats.move(project, rows[row].name, by)),
         });
   }

   private void set(string name, string key, string text)
   {
      if (key == Given.NAME)
      {
         edit($"Rename {word("stat")}", () => Stats.rename(project, name, text));
      }
      else if (key == Stats.LABEL && text.Length == 0)
      {
         report("A label can't be empty.");
      }
      else
      {
         string? value = text.Length == 0 || (key == Stats.TRANSFER && text == name) ? null : text;
         edit($"Stat {key}", () => Stats.set_text(project, name, key, value));
      }
   }

   private static bool flag_of(StatRow row, string flag) => flag switch
   {
      Stats.POOL => row.pool, Stats.ORDER => row.order, Stats.ODDS => row.odds, Stats.STAGE => row.stage,
      _ => row.trait,
   };
}
