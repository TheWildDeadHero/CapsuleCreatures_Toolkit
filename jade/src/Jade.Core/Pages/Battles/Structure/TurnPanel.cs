using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What a turn does in which order.</summary>
internal sealed class TurnPanel : BattlePanel
{
   private const string NOTE =
      "The turn: who acts first (brackets, then speed, then the tie rule), the order hooks are dispatched in, and " +
      "what the end of each turn runs. Grey: the engine's default (the manifest leaves it out).";

   private const string DEFAULT_TIP = "engine default (the manifest leaves it out)";
   private const string EGGS = "rules";

   private static readonly Dictionary<string, string> choice_titles = new()
   {
      [Turn.TIE] = "Speed tie", [Turn.SWITCHING + ".send_out"] = "Send out",
      [Turn.SWITCHING + ".switch_in"] = "Switch-in hooks",
   };

   private readonly RowPart phases;
   private readonly RowPart order;

   /// <summary>Makes the panel.</summary>
   public TurnPanel(BattlePage page) : base(page)
   {
      (phases, order) = (new RowPart(this, "phases"), new RowPart(this, "effect order"));
   }

   /// <inheritdoc/>
   public override string id => "turn";

   /// <inheritdoc/>
   public override string title => "Turn";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      (JsonObject value, HashSet<string> usual) = Turn.value_of(battle);
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         Turn.problem_of(battle) is string problem ? new Label(problem, TextStyle.Error) : null,
         brackets(value.child_or_new(Turn.BRACKETS), usual), order_of(battle, value, usual),
         end_of_turn(battle, usual)));
   }

   private Button reset(string key, string tip)
   {
      return new Button("Engine default", () => edit("Engine default", () => Turn.reset(project, key))) { tip = tip };
   }

   private Group brackets(JsonObject given, HashSet<string> usual)
   {
      bool is_priority = given.text(Turn.MOVE_BRACKET) == TurnCompiler.MOVE_PRIORITY;
      return Fields.group("Action brackets (bigger acts first)", Fields.row(
      [
         .. Turn.bracket_names().Select(name => Fields.number(
            name, given.get(name) as long? ?? 0L, TurnCompiler.MIN_BRACKET, TurnCompiler.MAX_BRACKET,
            value => set(name, value)) with
         {
            enabled = name != Turn.MOVE_BRACKET || !is_priority,
            tip = usual.Contains($"{Turn.BRACKETS}.{name}") ? DEFAULT_TIP : null,
         }),
         new Check("each move's priority", is_priority,
                   is_on => set(Turn.MOVE_BRACKET, is_on ? TurnCompiler.MOVE_PRIORITY : 0L)),
         reset(Turn.BRACKETS, "The engine's brackets"),
      ]));

      void set(string name, object value) => edit("Turn bracket", () => Turn.set_bracket(project, name, value));
   }

   private Group order_of(BattleProject battle, JsonObject value, HashSet<string> usual)
   {
      List<string> sources = Turn.effect_order(battle);
      return Fields.group("Order",
         Fields.row(
         [
            .. Turn.CHOICES.Select(one => Fields.choice(
               choice_titles.GetValueOrDefault(one.Key, one.Key), one.Value, chosen(value, one.Key),
               word => edit($"Turn {one.Key}", () => Turn.set_choice(project, one.Key, word))) with
            { tip = usual.Contains(one.Key) ? DEFAULT_TIP : null }),
            new Check("Eggs may battle", Nurseries.refusals(battle).Any(one => one.system == EGGS && one.is_allowed),
                      is_on => edit("Eggs may battle", () => Nurseries.set_refusal(project, EGGS, "", is_on)))
            { tip = "Battle setup sends no egg in unless this is on (rules.allow_eggs)" },
         ]),
         order.node([new TableColumn("Effect order")],
                    sources.Select(IReadOnlyList<TableCell> (name) =>
                       [new TableCell(name) { style = usual.Contains(Turn.ORDER) ? TextStyle.Muted
                                             : TextStyle.Normal }]),
                    new RowActions
                    {
                       move = (row, by) => edit("Effect order", () => Turn.move_source(project, sources[row], by)),
                       more = _ => [reset(Turn.ORDER, "The engine's order")],
                    }));
   }

   private static string? chosen(JsonObject value, string key)
   {
      string[] parts = key.Split('.');
      return parts.Length > 1 ? value.child(parts[0])?.text(parts[1]) : value.text(key);
   }

   private Group end_of_turn(BattleProject battle, HashSet<string> usual)
   {
      List<PhaseRow> rows = Turn.phases(battle);
      int? now = phases.picked(rows.Count);
      TextStyle style = usual.Contains(Turn.END) ? TextStyle.Muted : TextStyle.Normal;
      return Fields.group("End of turn, in order",
         phases.node(
            [new TableColumn("#"), new TableColumn("Phase"), new TableColumn("Runs")],
            rows.Select(IReadOnlyList<TableCell> (one) =>
            [
               Fields.shown((long)one.index), new TableCell(one.run ?? "?") { style = style },
               one.run == Turn.BATTLERS ? string.Join(", ", one.runs) : one.each is null ? "" : $"each {one.each}",
            ]),
            new RowActions
            {
               add_text = "Add...",
               add = () => ask_one("Add phase", "Phase:", TurnCompiler.END_PHASES,
                                   run => edit("Add phase", () => Turn.add_phase(project, run, now + 1))),
               remove = row => edit("Remove phase", () => Turn.remove_phase(project, row)),
               move = (row, by) => edit("Move phase", () => Turn.move_phase_to(project, row, row + by)),
               more = _ => [reset(Turn.END, "The engine's phases")],
            }),
         now is int at ? phase(battle, rows[at], at) : null);
   }

   private Column phase(BattleProject battle, PhaseRow row, int at)
   {
      bool is_battlers = row.run == Turn.BATTLERS;
      List<string> all = [.. row.runs, .. Turn.effect_order(battle).Except(row.runs)];
      return Fields.column(
         Fields.note($"{row.run}: {(row.run is null ? "" : Turn.note_of(row.run))}"),
         is_battlers ? new Check("Sources: the effect order", row.sources is null,
                                 is_on => set_sources(is_on ? null : all))
            : null,
         is_battlers ? Fields.ticks("Sources", all, row.runs, set_sources) with { enabled = row.sources is not null }
            : null,
         row.each is null ? null
            : Fields.choice("Residual for", TurnCompiler.PHASE_EACH, row.each,
                            each => edit("Phase each", () => Turn.set_phase_each(project, at, each))));

      void set_sources(List<string>? names) => edit("Phase sources", () => Turn.set_phase_sources(project, at, names));
   }
}
