using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Pages.Battles.Logic;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What transformations read and how creatures train.</summary>
internal sealed class GrowthPanel : BattlePanel
{
   private const string NOTE =
      "A species' rules (Content > Species: Transformations, Forms) are expressions over the record, its stats " +
      "(stat.NAME), its species' fields (species.NAME), the trigger, the item and the context values below. Training " +
      "values are gained for each defeated foe by everyone sharing its experience.";

   private const string SET = "Set transformation";
   private const string TRAIN = "Set training";
   private const int VALUES = 2;

   private readonly RowPart contexts;

   /// <summary>Makes the panel.</summary>
   public GrowthPanel(BattlePage page) : base(page) => contexts = new RowPart(this, "contexts");

   /// <inheritdoc/>
   public override string id => "growth_training";

   /// <inheritdoc/>
   public override string title => "Growth & training";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Scroll(Fields.column(
         Fields.note(NOTE), transformation(battle), context_values(battle), training(battle), new Label("Rules"),
         Fields.table(["#", "Rule", "When", "Looked at on", "Reads"], rules(battle))));
   }

   private Group transformation(BattleProject battle)
   {
      JsonObject given = Transformation.section(battle);
      List<string> cancel = given.texts(Transformation.CANCEL);
      return Fields.group("Transformation",
         Fields.row([new Label("Player may stop"), .. Transformation.CANCELLABLE.Select(trigger => new Check(
            trigger, cancel.Contains(trigger), is_on => edit(SET, () => Transformation.set_cancel(
               project, Transformation.CANCELLABLE.Where(one => one == trigger ? is_on
                                                         : cancel.Contains(one)).ToList()))))]),
         Fields.expression("Blocked while", given.text(Transformation.BLOCKED),
                           text => edit(SET, () => Transformation.set_blocked(project,
                                                                              text.Length > 0 ? text : null))) with
         { placeholder = "none (e.g. held_item == still_stone && trigger != item_use)" },
         new Check("A transformed creature learns its new species' moves of its level", Transformation.learns(battle),
                   is_on => edit(SET, () => Transformation.set_learn(project, is_on))),
         Fields.optional_choice("Form role", Transformation.form_role_choices(battle),
                                given.text(Transformation.FORM_ROLE),
                                role => edit(SET, () => Transformation.set_form_role(project, role))));
   }

   private Group context_values(BattleProject battle)
   {
      List<ContextRow> rows = Transformation.contexts(battle);
      return Fields.group("Context values", contexts.node(
         [
            new TableColumn("#"), new TableColumn("Name"), new TableColumn("Values (or range lo,hi)", CellKind.Text),
            new TableColumn("Default", CellKind.Text), new TableColumn("From"), new TableColumn("Read by"),
         ],
         rows.Select(IReadOnlyList<TableCell> (row) =>
         [
            Fields.shown((long)row.index), row.name,
            row.values.Count > 0 ? string.Join(", ", row.values) : $"{row.low},{row.high}",
            row.usual < row.values.Count ? row.values[(int)row.usual] : Fields.shown(row.usual),
            row.is_clock ? "the clock" : "the game", Fields.listed(row.readers, "-"),
         ]),
         new RowActions
         {
            commit = (row, column, text) => start(() => change(rows[row].name, column, text.Trim())),
            add_text = "Add...",
            add = () => start(add_context),
            remove = row => edit("Remove context value", () => Transformation.remove_context(project, rows[row].name)),
         }));
   }

   private async Task add_context()
   {
      const string TITLE = "Add context value";

      if (await host.ask_text(TITLE, "Name (a lower-case identifier):") is string name && name.Trim().Length > 0 &&
          await host.ask_text(TITLE, "Value names, comma separated (empty: a number):") is string values)
      {
         List<string> names = Asked.names(values);
         edit(TITLE, () => Transformation.add_context(project, name.Trim(), names.Count > 0 ? names : null));
      }
   }

   private async Task change(string name, int column, string text)
   {
      const string TITLE = "Set context value";

      if (column != VALUES)
      {
         object? usual = Fields.typed(text) is long number ? number : text.Length > 0 ? text : null;
         edit(TITLE, () => Transformation.set_context(project, name, Transformation.DEFAULT, usual));
         return;
      }

      List<string> parts = Asked.names(text);

      if (parts.Count > 0 && parts.All(part => Fields.typed(part) is not null))
      {
         JsonArray range = new(parts.Select(part => (object?)Fields.typed(part)));
         edit(TITLE, () => Transformation.set_context(project, name, Transformation.RANGE, range));
      }
      else if (Transformation.value_moves(project, name, string.Join(",", parts)) is not string warning ||
               await host.confirm("Context values", $"{warning}\n\nChange them anyway?", "Change"))
      {
         edit(TITLE, () => Transformation.set_context(project, name, Transformation.VALUES,
                                                      parts.Count > 0 ? new JsonArray(parts) : null));
      }

      refresh();
   }

   private Group training(BattleProject battle)
   {
      JsonObject? given = Transformation.training(battle);
      return Fields.group("Training",
         new Check("Training values", given is not null, is_on => turn_training(battle, is_on)),
         given is null ? null : training_form(battle, given));
   }

   private void turn_training(BattleProject battle, bool is_on)
   {
      if (!is_on)
      {
         edit("Training off", () => Transformation.disable_training(project));
      }
      else if (Transformation.gain_formulas(battle).FirstOrDefault() is string formula)
      {
         edit("Training on", () => Transformation.enable_training(project, formula));
      }
      else
      {
         report($"training: the ruleset has no formula taking ({string.Join(", ", GrowthCompiler.GAIN_ARGUMENTS)}) " +
                "(Logic > Rules)");
      }
   }

   private Column training_form(BattleProject battle, JsonObject given)
   {
      List<string> stats = Stats.rows(battle).Select(one => one.name).ToList();
      List<string> fields = SpeciesFields.names(battle);
      long most = Transformation.stat_cap_max(battle);
      string? gain = given.text(Transformation.GAIN);
      return Fields.column(
         Fields.row(
            Fields.choice("Gain per foe", Transformation.gain_formulas(battle), gain,
                          name => set(Transformation.GAIN, name)),
            new Label($"({string.Join(", ", GrowthCompiler.GAIN_ARGUMENTS)})"),
            new Button("Formula...", () => page.open_rule(gain!))
            { tip = "Show the formula on Logic > Rules", enabled = gain is not null }),
         Fields.row(
            Fields.number("Most of one stat", given.get(Transformation.STAT_CAP), 0, most,
                          value => set(Transformation.STAT_CAP, value)),
            Fields.number("Most in all", given.get(Transformation.TOTAL_CAP), 0, most * stats.Count,
                          value => set(Transformation.TOTAL_CAP, value)),
            Fields.optional_choice("Gain point", Transformation.training_points(battle),
                                   given.text(Transformation.POINT),
                                   point => set(Transformation.POINT, point))),
         new Label("Yields"),
         Fields.row(stats.Select(stat => Fields.optional_choice(
            stat, fields, given.child(Transformation.YIELDS)?.text(stat),
            field => edit("Training yield", () => Transformation.set_yield(project, stat, field))))));

      void set(string part, object? value) => edit(TRAIN, () => Transformation.set_training(project, part, value));
   }

   private static IEnumerable<IReadOnlyList<string>> rules(BattleProject battle)
   {
      return (battle.compile().battle?.growth_rules.rules ?? []).Select(IReadOnlyList<string> (rule, i) =>
      [
         Fields.shown((long)i), rule.owner, rule.expr,
         string.Join(", ", GrowthCompiler.TRIGGERS.Where((_, bit) => (rule.triggers >> bit & 1) != 0)),
         string.Join(", ", rule.used.Order(StringComparer.Ordinal)),
      ]);
   }
}
