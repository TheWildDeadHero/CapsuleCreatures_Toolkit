using System.Globalization;
using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The stages: what raises and lowers stats and critical hits in battle.</summary>
internal sealed class StagesPanel : BattlePanel
{
   private const string NOTE =
      "A stage's place is its index. Effect code names it (stage target atk -1); its label is the in-game text. A " +
      "table " +
      "holds one entry per stage value from the lowest (multipliers num/den, odds n/m for the crit stage); a formula " +
      "is a named ruleset formula of (value, stage); neither scales by x1.";

   private const string NO_FORMULA = "The ruleset has no named formula of two arguments (value, stage).";
   private const long PREVIEW_VALUE = 100;
   private const int LOWEST = 5;

   private readonly RowPart stages;
   private readonly RowPart entries;

   /// <summary>Makes the panel.</summary>
   public StagesPanel(BattlePage page) : base(page)
   {
      (stages, entries) = (new RowPart(this, "stages"), new RowPart(this, "stage entries"));
   }

   /// <inheritdoc/>
   public override string id => "stages";

   /// <inheritdoc/>
   public override string title => "Stages";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<StageRow> rows = Stages.rows(battle);
      List<string> targets = battle.targets();
      StageRow? now = stages.picked(rows.Count) is int at ? rows[at] : null;
      string budget = string.Join(", ", targets.Select(
         target => $"{rows.Count}/{Stages.most([target])} {target.ToUpperInvariant()}"));
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         new Label("Stages per target: " + budget, targets.Any(target => rows.Count > Stages.most([target]))
            ? TextStyle.Error : TextStyle.Normal),
         table(battle, rows), now is null ? new Label("No stage selected.") : entry_table(battle, now)));
   }

   private Node table(BattleProject battle, List<StageRow> rows)
   {
      List<string> stats = Stats.rows(battle).Where(one => !one.pool).Select(one => one.name).ToList();
      List<string> formulas = Stages.formula_choices(battle);
      return stages.node(
         [
            new TableColumn("#"), new TableColumn("Name", CellKind.Text), new TableColumn("Label", CellKind.Text),
            new TableColumn("Kind"), new TableColumn("Stat", CellKind.Choice) { options = stats },
            new TableColumn("Lowest", CellKind.Text), new TableColumn("Highest", CellKind.Text),
            new TableColumn("Scales by", CellKind.Choice) { options = Stages.MODES },
            new TableColumn("Formula", CellKind.Choice) { options = [Fields.NONE, .. formulas] },
         ],
         rows.Select(cells),
         new RowActions
         {
            commit = (row, column, text) => change(battle, rows[row], column, text.Trim()), add_text = "Add...",
            add = () => ask_one("Add stage", "Kind:", [Stages.STAT, Stages.CRIT], kind => add(battle, rows, kind)),
            remove = row => edit("Remove stage", () => Stages.remove(project, rows[row].name!)),
            move = (row, by) => edit("Move stage", () => Stages.move(project, rows[row].name!, by)),
         });
   }

   private static IReadOnlyList<TableCell> cells(StageRow one)
   {
      bool is_stat = one.kind == Stages.STAT;
      return
      [
         Fields.shown((long)one.index), one.name ?? "",
         new TableCell(one.label ?? "")
         {
            style = one.is_labelled ? TextStyle.Normal : TextStyle.Muted,
            tip = one.is_labelled ? null : "The default: the stat's label, else the name (type one to set it)",
         },
         one.kind ?? "", new TableCell(one.stat ?? "") { enabled = is_stat }, Fields.shown(one.range?.low),
         Fields.shown(one.range?.high), one.mode,
         new TableCell(one.formula ?? Fields.NONE) { enabled = one.kind != Stages.CRIT },
      ];
   }

   private void add(BattleProject battle, List<StageRow> rows, string kind)
   {
      if (kind != Stages.STAT)
      {
         edit("Add stage", () => Stages.add(project, kind));
         return;
      }

      List<string> free = Stats.rows(battle).Where(one => !one.pool && rows.All(stage => stage.stat != one.name))
         .Select(one => one.name).ToList();

      if (free.Count == 0)
      {
         report("Every stat but the pool stat has a stage already.");
         return;
      }

      ask_one("Add stage", "Stat:", free, stat => edit("Add stage", () => Stages.add(project, kind, null, stat)));
   }

   private void change(BattleProject battle, StageRow one, int column, string text)
   {
      const int NAME = 1, LABEL = 2, STAT = 4, HIGHEST = 6, MODE = 7;
      string name = one.name!;

      switch (column)
      {
         case NAME:
            edit("Rename stage", () => Stages.rename(project, name, text));
            break;
         case LABEL:
            edit("Stage label", () => Stages.set_label(project, name, text.Length > 0 ? text : null));
            break;
         case STAT:
            edit("Stage stat", () => Stages.set_stat(project, name, text));
            break;
         case LOWEST or HIGHEST when Fields.typed(text) is long value:
            (long low, long high) = one.range ?? (0, 0);
            edit("Stage range", () => Stages.set_range(project, name, column == LOWEST ? value : low,
                                                       column == HIGHEST ? value : high));
            break;
         case LOWEST or HIGHEST:
            report("A stage's range is whole numbers.");
            break;
         case MODE:
            set_mode(name, text, Stages.formula_choices(battle).FirstOrDefault());
            break;
         default:
            set_mode(name, text == Fields.NONE ? Stages.NONE : Stages.FORMULA, text);
            break;
      }
   }

   private void set_mode(string name, string mode, string? formula)
   {
      if (mode == Stages.FORMULA && formula is null)
      {
         report(NO_FORMULA);
         return;
      }

      edit("Stage scaling", () => Stages.set_mode(project, name, mode, mode == Stages.FORMULA ? formula : null));
   }

   private Node entry_table(BattleProject battle, StageRow one)
   {
      if (one.range is not (long low, long high))
      {
         return new Label($"{one.name} has no range.");
      }

      string text = $"{one.name}: entries per stage value, and what the engine makes of " +
                    (one.kind == Stages.CRIT ? "odds" : $"a value of {PREVIEW_VALUE}");
      Dictionary<int, StagePreview> results = [];

      try
      {
         results = Stages.preview(battle, one.name!, PREVIEW_VALUE).ToDictionary(row => row.stage);
      }
      catch (DocumentError error)
      {
         text += $" (no results while the data does not compile: {error.Message})";
      }

      List<int> values = Enumerable.Range((int)low, (int)Math.Max(0, high - low + 1)).ToList();
      return Fields.column(new Label(text), entries.node(
         [new TableColumn("Stage"), new TableColumn("Entry", CellKind.Text), new TableColumn("Means"),
          new TableColumn("Result")],
         values.Select(IReadOnlyList<TableCell> (stage, i) =>
         [
            stage.ToString("+0;-0;0", CultureInfo.InvariantCulture),
            new TableCell(one.table is JsonArray table && i < table.Count ? Stages.entry_text(table[i]) : "x1")
            {
               enabled = one.mode != Stages.FORMULA,
               tip = one.mode == Stages.TABLE ? null : "Typing an entry gives the stage a table (x1 elsewhere)",
            },
            results.GetValueOrDefault(stage)?.how ?? "", results.GetValueOrDefault(stage)?.result ?? "",
         ]),
         new RowActions
         {
            commit = (row, _, entry) => edit("Stage table",
                                             () => Stages.set_entry(project, one.name!, values[row], entry.Trim())),
         }));
   }
}
