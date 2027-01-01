using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The steps of the ruleset's pipelines, its points, and a calculator for hits.</summary>
internal sealed class PipelinesPanel : BattlePanel
{
   private const string CALCULATOR = "calculator";
   private const string POINTS = "points";
   private const string CLAMP_TIP = "The value is cut to this range; an emptied end takes the clamp away";
   private const string NEW_VARIABLE = "v";
   private const string NEW_EXPRESSION = "0";
   private const string NEW_ROLL = "roll";
   private const string NEW_SPAN = "1";

   private readonly RowPart steps;
   private readonly DamagePart calculator;
   private readonly PointsPart points;
   private string pipeline = Pipelines.names[0];
   private string side = CALCULATOR;

   /// <summary>Makes the panel.</summary>
   public PipelinesPanel(BattlePage page) : base(page)
   {
      steps = new RowPart(this, "steps");
      calculator = new DamagePart(this);
      points = new PointsPart(this);
   }

   /// <inheritdoc/>
   public override string id => "pipelines";

   /// <inheritdoc/>
   public override string title => "Pipelines & Points";

   /// <inheritdoc/>
   protected override Document document => project.ruleset;

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      Node shown = side == POINTS ? points.node(battle) : calculator.node(battle);
      return new Split(true,
         new Scroll(steps_node(battle)) { weight = 2 },
         new Tabs([new Tab(CALCULATOR, "Damage calculator"), new Tab(POINTS, "Points")], side, tab =>
         {
            side = tab;
            refresh();
         }, new Scroll(shown)) { weight = 3 });
   }

   private Column steps_node(BattleProject battle)
   {
      JsonArray all = Pipelines.shown_steps(battle.ruleset, pipeline);
      (List<StepRow> rows, string? problem, _) = Pipelines.report(battle, pipeline);
      rows = rows.Count == all.Count ? rows : [];
      bool is_default = Pipelines.is_engine_default(battle.ruleset, pipeline);
      PipelineContract contract = PipelineContracts.PIPELINES[pipeline];
      int? now = steps.picked(all.Count);
      return Fields.column(
         Choice.of("Pipeline", Pipelines.names, pipeline, name =>
         {
            pipeline = name;
            steps.pick(0);
            refresh();
         }) with { key = "pipeline" },
         Fields.note($"Inputs: {string.Join(", ", contract.inputs)}. Sets: " +
                     $"{string.Join(", ", contract.outputs.Keys)} " +
                     "(the first is the result)."),
         default_node(is_default),
         steps.node([new TableColumn("#"), new TableColumn("Step"), new TableColumn("Range")],
                    all.Index().Select(IReadOnlyList<TableCell> (one) => cells(one.Index, one.Item, rows, is_default)),
                    new RowActions
                    {
                       remove = at => edit_rules("Remove step",
                                                 () => Pipelines.remove_step(battle.ruleset, pipeline, at)),
                       move = (at, by) => edit_rules("Move step",
                                                     () => Pipelines.move_step(battle.ruleset, pipeline, at, by)),
                    }),
         problem is null ? null : new Label($"Not analysed: {problem}", TextStyle.Error) { selectable = true },
         Fields.row(Pipelines.STEP_KINDS.Select(kind => new Button($"Add {kind}", () => add(battle, kind, all, now))
         {
            tip = $"Add a {kind} step after the selected one",
         })),
         now is int at && all[at] is JsonObject step ? step_node(battle, step, at, rows.ElementAtOrDefault(at)) : null);
   }

   private Row? default_node(bool is_default)
   {
      return !PipelineContracts.OPTIONAL_PIPELINES.ContainsKey(pipeline) ? null : new Row(
         new Label(is_default ? Pipelines.default_note(pipeline) + ": the ruleset leaves it out; an edit starts from " +
                                "these steps" : "", TextStyle.Muted) { weight = 1 },
         new Button("Engine default", () => edit_rules("Engine default pipeline",
                                                       () => Pipelines.reset(project.ruleset, pipeline)))
         {
            enabled = !is_default,
            tip = "Leave this pipeline out of the ruleset: the engine runs its default steps",
         });
   }

   private static List<TableCell> cells(int index, object? step, List<StepRow> rows, bool is_default)
   {
      string text;

      try
      {
         text = Pipelines.text_of(step as JsonObject ?? []);
      }
      catch (DocumentError error)
      {
         text = $"(not a step: {error.Message})";
      }

      StepRow? row = rows.ElementAtOrDefault(index);
      string range = row is null ? "" : $"[{row.bounds.low}, {row.bounds.high}]" + (row.clamp_active ? "  clamps" : "");
      TextStyle style = is_default ? TextStyle.Muted : TextStyle.Normal;
      return [new TableCell($"{index}") { style = style }, new TableCell(text) { style = style },
              new TableCell(range) { style = row?.clamp_active == true ? TextStyle.Warning : style }];
   }

   private void add(BattleProject battle, string kind, JsonArray all, int? now)
   {
      JsonObject? beside = now is int at ? all[at] as JsonObject : null;
      string? variable = beside is null ? null : beside.ContainsKey(Pipelines.POINT) ? beside.text(Pipelines.ON)
         : beside.text(Pipelines.LET) ?? beside.text(Pipelines.ROLL);
      string? point = Pipelines.point_names(battle.ruleset).FirstOrDefault();

      if (kind == Pipelines.POINT && point is null)
      {
         report("The ruleset has no points: add one first.");
         return;
      }

      int place = now + 1 ?? 0;
      bool is_done = edit_rules($"Add {kind} step", () => Pipelines.add_step(battle.ruleset, pipeline, kind switch
      {
         Pipelines.LET => Pipelines.made(kind, variable ?? NEW_VARIABLE, variable ?? NEW_EXPRESSION),
         Pipelines.POINT => Pipelines.made(kind, variable ?? NEW_VARIABLE, point),
         _ => Pipelines.made(kind, NEW_ROLL, NEW_SPAN),
      }, place));

      if (is_done)
      {
         steps.pick(place);
         refresh();
      }
   }

   private Group step_node(BattleProject battle, JsonObject step, int index, StepRow? row)
   {
      string kind;

      try
      {
         kind = Pipelines.kind_of(step);
      }
      catch (DocumentError error)
      {
         return Fields.group("Step", new Label(error.Message, TextStyle.Error));
      }

      ExpressionNames names = Expressions.of_pipeline(battle, pipeline, index);
      return Fields.group($"Step: {kind}",
         Fields.text("Variable", step.get(kind == Pipelines.POINT ? Pipelines.ON : kind),
                     text => set(index, kind == Pipelines.POINT ? Pipelines.ON : kind, text)),
         kind switch
         {
            Pipelines.POINT => Fields.choice("Point", Pipelines.point_names(battle.ruleset), step.text(Pipelines.POINT),
                                             text => set(index, Pipelines.POINT, text)),
            Pipelines.ROLL => Fields.expression("Span", step.get(Pipelines.SPAN),
                                                text => set(index, Pipelines.SPAN, text), names.words),
            _ => Fields.expression("Expression", step.get(Pipelines.EXPRESSION),
                                   text => set(index, Pipelines.EXPRESSION, text), names.words),
         },
         kind == Pipelines.LET ? clamp_node(step, index) : null,
         new Label(analysis_of(row), TextStyle.Muted) { key = "analysed" },
         row?.range is null ? null : new Label(
            row.clamp_active ? "The clamp can engage: some values are cut to the range."
               : "The clamp never engages (the value always fits).",
            row.clamp_active ? TextStyle.Warning : TextStyle.Muted));
   }

   private Row clamp_node(JsonObject step, int index)
   {
      JsonArray? range = step.array(Pipelines.RANGE);
      string low = Fields.shown(range?.ElementAtOrDefault(0));
      string high = Fields.shown(range?.ElementAtOrDefault(1));
      return Fields.row(new TextField("Clamp: lowest", low, text => clamp(index, range is not null, text, high))
                        {
                           key = "lowest", tip = CLAMP_TIP,
                        },
                        new TextField("highest", high, text => clamp(index, range is not null, low, text))
                        {
                           key = "highest", tip = CLAMP_TIP,
                        });
   }

   private void clamp(int index, bool had_range, string low, string high)
   {
      bool is_whole = low.Trim().Length > 0 && high.Trim().Length > 0;
      string only = low.Trim().Length > 0 ? low : high;
      set(index, Pipelines.RANGE, is_whole ? new JsonArray([end(low), end(high)])
             : had_range || only.Trim().Length == 0 ? null : new JsonArray([end(only), end(only)]));
   }

   /// <summary>The end of a range as the ruleset holds it: a number, or the name of a constant.</summary>
   internal static object end(string text) => Fields.typed(text) is long number ? number : text.Trim();

   private void set(int index, string key, object? value)
   {
      edit_rules($"Edit step {key}", () => Pipelines.set_step(project.ruleset, pipeline, index, key, value));
   }

   private static string analysis_of(StepRow? row)
   {
      return row is null ? "(the ruleset does not compile: no analysis)"
         : row.analysed is Bounds before
            ? $"[{before.low}, {before.high}] before the clamp; {row.variable} is [{row.bounds.low}, " +
              $"{row.bounds.high}] after it"
            : $"{row.variable} is [{row.bounds.low}, {row.bounds.high}] after this step";
   }
}
