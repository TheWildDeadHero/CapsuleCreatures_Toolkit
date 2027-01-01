using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The moves: type, power, accuracy, cost.</summary>
internal sealed class MovesPanel : EntryPanel
{
   private const string CATEGORY = "category";
   private const string ACCURACY = "accuracy";
   private const string FLAGS = "flags";
   private const string COST_NOTE = "a whole number (0: free) or a named formula of (value, max); empty: the default";
   private const string FALLBACK_NOTE = "the fallback move (rules.fallback_move) pays nothing";

   private const string LOGIC_NOTE =
      "What the move does is its effect logic: its block in the battle's .ceffect sources. Edit it in Logic > Effects.";

   private readonly HandlersPart handlers;

   /// <summary>Makes the panel.</summary>
   public MovesPanel(BattlePage page) : base(page, BattleKinds.MOVES)
   {
      handlers = new HandlersPart(this, BattleKinds.MOVES);
   }

   /// <inheritdoc/>
   public override string id => "moves";

   /// <inheritdoc/>
   public override string title => "Moves";

   /// <inheritdoc/>
   protected override Node form(BattleProject battle, string name, JsonObject entry)
   {
      bool never_misses = entry.ContainsKey(ACCURACY) && entry.get(ACCURACY) is null;
      long crit_most = Stages.rows(battle).FirstOrDefault(one => one.kind == Stages.CRIT)?.range?.high ?? 0;
      return Fields.column(
         Fields.row(
            Fields.choice(word("type"), battle.names(BattleKinds.TYPES), entry.text("type"), type => set("type", type)),
            Fields.choice(word("category"), battle.names(BattleKinds.CATEGORIES), Categories.of(battle, entry),
                          category => set(CATEGORY, category)),
            Fields.number("Power", entry.get("power", 0L), 0, Checks.U16_MAX, power => set("power", power))),
         Fields.row(
            Fields.number("Accuracy %", never_misses ? null : entry.get(ACCURACY, (long)Checks.PERCENT), 1,
                          Checks.PERCENT, accuracy => set(ACCURACY, accuracy)) with { enabled = !never_misses },
            new Check("never misses", never_misses, is_on => set_never_misses(name, is_on))),
         Fields.row(
            Fields.number("Priority", entry.get("priority", 0L), -MoveCompiler.MAX_PRIORITY, MoveCompiler.MAX_PRIORITY,
                          priority => set("priority", priority)),
            Fields.choice("Target", MoveCompiler.TARGETS, entry.text("target") ?? MoveCompiler.TARGETS[0],
                          target => set("target", target)),
            Fields.number("Crit stage", entry.get("crit_stage", 0L), 0, crit_most, stage => set("crit_stage", stage))),
         Fields.row(battle.structure.data.texts("move_flags").Select(flag => new Check(
            flag, entry.texts(FLAGS).Contains(flag), is_on => set_flag(battle, entry, flag, is_on)))),
         bases(battle, name),
         costs(battle, name),
         new Label(LOGIC_NOTE, TextStyle.Muted),
         new Button("Logic...", () => page.open_logic($"move:{name}")),
         handlers.node(battle, name));
   }

   private void set_never_misses(string name, bool is_on)
   {
      edit("Accuracy", () => BattleEntries.entry(project, BattleKinds.MOVES, name)[ACCURACY] =
                          is_on ? null : (object)(long)Checks.PERCENT);
   }

   private void set_flag(BattleProject battle, JsonObject entry, string flag, bool is_on)
   {
      List<string> had = entry.texts(FLAGS);
      List<string> known = battle.structure.data.texts("move_flags");
      set(FLAGS, new JsonArray(known.Where(one => one == flag ? is_on : had.Contains(one)).Concat(had.Except(known))),
          "Set flags");
   }

   private Row? bases(BattleProject battle, string name)
   {
      List<(string resource, string field, object? value)> rows = Resources.base_rows(battle, name);
      return rows.Count == 0 ? null : Fields.row(rows.Select(
         one => Fields.number($"{one.resource} base", one.value ?? 0L, 0, Checks.U8_MAX,
                              value => set(one.field, value, $"Set {one.resource} base")) with
         {
            tip = $"the move's {JsonText.repr(one.field)} field: the base of the move resource " +
                  $"{JsonText.repr(one.resource)}",
         }));
   }

   private Group costs(BattleProject battle, string name)
   {
      List<CostRow> rows = Resources.cost_rows(battle, name);
      Table table = new(
         [new TableColumn("Resource"), new TableColumn("Cost", CellKind.Text) { tip = COST_NOTE },
          new TableColumn("From")],
         rows.Select(IReadOnlyList<TableCell> (one) =>
         [
            $"{one.resource} ({one.scope})",
            new TableCell(one.is_default && !one.is_fallback ? "" : Fields.shown(one.amount))
            {
               enabled = !one.is_fallback, tip = one.is_fallback ? FALLBACK_NOTE : COST_NOTE,
            },
            source_of(one),
         ]).ToList())
      {
         key = "costs",
         commit = (row, _, text) => edit($"Set {rows[row].resource} cost", () => Resources.set_cost(
            project, name, rows[row].resource, text.Trim().Length > 0 ? text.Trim() : null)),
      };
      return new Group("Cost", new Column(
         table,
         rows.Count == 0 ? null : Fields.note($"Named formulas: " +
                                              $"{NamedList.or_none(Resources.formula_choices(battle))}"),
         new Button("Default cost", () => edit("Default cost", () => Resources.reset_cost(project, name)))
         {
            enabled = rows.Any(one => !one.is_default),
         }));
   }

   private static string source_of(CostRow row)
   {
      return row.is_fallback ? FALLBACK_NOTE : !row.is_default ? "this move"
         : row.amount is 0L ? "default: pays nothing" : $"default: {Fields.shown(row.amount)}";
   }
}
