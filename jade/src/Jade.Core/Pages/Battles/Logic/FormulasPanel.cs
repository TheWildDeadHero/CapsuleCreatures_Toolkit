using System.Globalization;
using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The ruleset's formulas and a place to try them.</summary>
internal sealed class FormulasPanel : BattlePanel
{
   private const string NOTE =
      "Formulas are integer expressions (see the engine's ruleset_compiler.py). The engine refuses any formula that " +
      "could overflow or divide by zero.";

   private const int EXPRESSION = 1;
   private const int LOWEST = 2;
   private const long USUAL_VALUE = 50;
   private static readonly Bounds usual_range = new(0, 9999);

   private readonly RowPart formulas;
   private readonly Dictionary<string, long> values = [];

   /// <summary>Makes the panel.</summary>
   public FormulasPanel(BattlePage page) : base(page) => formulas = new RowPart(this, "formulas");

   /// <inheritdoc/>
   public override string id => "rules";

   /// <inheritdoc/>
   public override string title => "Formulas";

   /// <inheritdoc/>
   protected override Document document => project.ruleset;

   /// <summary>Selects a formula; false if there is none of that name.</summary>
   public bool pick(string name)
   {
      int at = Formulas.all(project).IndexOf(name);
      formulas.pick(Math.Max(0, at));
      refresh();
      return at >= 0;
   }

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<string> names = Formulas.all(battle);
      (List<Formula> made, string? problem) = FormulaRuns.report(battle);
      string? wrong = FormulaRuns.named_in(problem, names);
      string? now = formulas.picked(names.Count) is int at ? names[at] : null;
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         problem is null ? null : new Label($"Ruleset: {problem}", TextStyle.Error) { selectable = true },
         table(battle, names, made, wrong, problem), now is null ? null
            : editor(battle, now, now == wrong ? problem : null),
         now is null ? null : trial(battle, now)));
   }

   private Node table(BattleProject battle, List<string> names, List<Formula> made, string? wrong, string? problem)
   {
      return formulas.node(
         [
            new TableColumn("Formula"), new TableColumn("Expression", CellKind.Text),
            new TableColumn("Lowest", CellKind.Text),
            new TableColumn("Highest", CellKind.Text), new TableColumn("Analysed range"),
         ],
         names.Select(IReadOnlyList<TableCell> (name) =>
         {
            JsonObject given = Formulas.entry(battle, name);
            JsonArray range = given.array(Formulas.RANGE) ?? [0L, 0L];
            Formula? one = made.FirstOrDefault(formula => formula.name == name);
            string analysed = name == wrong ? "error (see tool tip)"
               : one is null ? "" : one.bounds + (one.clamp_active ? " clamps" : "");
            TextStyle style = name == wrong ? TextStyle.Error : TextStyle.Normal;
            return new[]
            {
               name, given.text(Formulas.EXPRESSION) ?? "", Fields.shown(range.ElementAtOrDefault(0)),
               Fields.shown(range.ElementAtOrDefault(1)), analysed,
            }.Select(text => new TableCell(text) { style = style, tip = name == wrong ? problem : null }).ToList();
         }),
         new RowActions
         {
            commit = (row, column, text) => change(names[row], column, text.Trim()), add_text = "Add named formula...",
            add = () => start(add),
            remove = row => edit_rules("Remove formula", () => Formulas.remove(project, names[row])),
         });
   }

   private void change(string name, int column, string text)
   {
      if (column == EXPRESSION)
      {
         edit_rules("Formula", () => Formulas.set(project, name, text));
      }
      else if (Fields.typed(text) is long value)
      {
         edit_rules("Formula", () => Formulas.set(project, name, null, column == LOWEST ? value : null,
                                                  column == LOWEST ? null : value));
      }
      else
      {
         report("Ranges are whole numbers.");
      }
   }

   private async Task add()
   {
      const string TITLE = "Add named formula";

      if (await host.ask_text(TITLE, "Name (a lower-case identifier):") is string name && name.Trim().Length > 0 &&
          await host.ask_text(TITLE, "Its arguments, comma separated:") is string arguments)
      {
         edit_rules(TITLE, () => Formulas.set(project, name.Trim(), null, null, null, Asked.names(arguments)));
      }
   }

   private Column editor(BattleProject battle, string name, string? problem)
   {
      ExpressionNames names = Expressions.of_formula(battle, name);
      return Fields.column(
         new Label(name, TextStyle.Heading),
         Fields.expression("Expression", Formulas.entry(battle, name).text(Formulas.EXPRESSION),
                           text => edit_rules("Formula", () => Formulas.set(project, name, text)), names.words,
                           problem),
         Fields.note($"Inputs: {Fields.listed(names.inputs)}. Constants: {Fields.listed(names.constants)}. " +
                     $"Binds from weak to strong: {Expressions.precedence}"));
   }

   private Row trial(BattleProject battle, string name)
   {
      List<(string name, Bounds? range)> inputs = FormulaRuns.inputs_of(battle, name);
      Dictionary<string, long> given = inputs.ToDictionary(
         one => one.name, one => (one.range ?? usual_range).clamp(values.GetValueOrDefault(one.name, USUAL_VALUE)));
      string result;

      try
      {
         result = "= " + FormulaRuns.run(battle, name, given).ToString(CultureInfo.InvariantCulture);
      }
      catch (DocumentError error)
      {
         result = error.Message;
      }

      return Fields.row(
      [
         new Label("Try"),
         .. inputs.Select(one =>
         {
            Bounds range = one.range ?? usual_range;
            return Fields.number(one.name, given[one.name], range.low, range.high, value =>
            {
               values[one.name] = value;
               refresh();
            });
         }),
         new Label(result) { selectable = true, key = "result" },
      ]);
   }
}
