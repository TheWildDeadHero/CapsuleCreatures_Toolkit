using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The pools a battler spends or loses.</summary>
internal sealed class ResourcesPanel : BattlePanel
{
   private const string REFILL = "(refill each battle)";
   private const int NAME_COLUMN = 1;
   private const int LABEL_COLUMN = 2;
   private const int SCOPE_COLUMN = 3;

   private const string NOTE =
      "Resources are the pools a battler spends or loses, paid in this order. A battler resource has one pool per " +
      "battler " +
      "(its maximum is a stat); a move resource one per move slot (each move states its base field; the maximum is a " +
      "named formula of (base, raises), or the base). A persist role keeps the pool in the record between battles; " +
      "without one it is refilled at the start of every battle. Exactly one resource faints its battler when empty: " +
      "the hit points. Moves pay their cost (Content > Moves; default 1 of every move resource).";

   private readonly RowPart table;

   /// <summary>Makes the panel.</summary>
   public ResourcesPanel(BattlePage page) : base(page) => table = new RowPart(this, "resources");

   /// <inheritdoc/>
   public override string id => "resources";

   /// <inheritdoc/>
   public override string title => "Resources";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<ResourceRow> rows = Resources.rows(battle);
      return new Scroll(Fields.column(
         Fields.note(NOTE), Fields.note(budget(battle, rows)),
         table.node(
            [
               new TableColumn("#"), new TableColumn("Name", CellKind.Text), new TableColumn("Label", CellKind.Text),
               new TableColumn("Scope", CellKind.Choice) { options = [Resources.BATTLER, Resources.MOVE] },
               new TableColumn("Paid by"),
            ],
            rows.Select(IReadOnlyList<TableCell> (one) =>
               [Fields.shown((long)one.index), one.name, one.label, one.scope ?? "", $"{one.payers} move(s)"]),
            new RowActions
            {
               commit = (row, column, text) => change(rows[row].name, column, text.Trim()),
               remove = row => edit("Remove resource", () => Resources.remove(project, rows[row].name)),
               move = (row, by) => edit("Move resource", () => Resources.move(project, rows[row].name, by)),
               more = _ => [adder(Resources.BATTLER, "Add battler...",
                                  "Add a battler resource (one pool per battler; its maximum is a stat)"),
                            adder(Resources.MOVE, "Add move...",
                                  "Add a move resource (one pool per move slot; every move gets its base field)")],
            }),
         table.picked(rows.Count) is int at ? form(battle, rows[at]) : null));
   }

   private Button adder(string scope, string text, string tip)
   {
      return new Button(text, () => ask_name($"Add {scope} resource", "", name => edit(
         "Add resource", () => Resources.add(project, name, scope)), "Name (lower case):")) { tip = tip };
   }

   private void change(string name, int column, string text)
   {
      switch (column)
      {
         case NAME_COLUMN:
            edit("Rename resource", () => Resources.rename(project, name, text));
            break;
         case LABEL_COLUMN:
            set(name, Resources.LABEL, text.Length > 0 ? text : null);
            break;
         case SCOPE_COLUMN:
            edit("Resource scope", () => Resources.set_scope(project, name, text));
            break;
      }
   }

   private void set(string name, string key, object? value)
   {
      edit($"Resource {key}", () => Resources.set(project, name, key, value));
   }

   private Group form(BattleProject battle, ResourceRow row)
   {
      List<string> formulas = Resources.formula_choices(battle);
      List<string> roles = Resources.role_choices(battle, row.scope, row.name);
      return Fields.group(row.label, Fields.row(
         row.is_of_moves ? null : Fields.choice("Stat (max)", Stats.names(battle), row.stat,
                                                put<string>(Resources.STAT)),
         !row.is_of_moves ? null : Fields.text("Base field", row.base_field, value => set(row.name, Resources.BASE,
                                                                                         value?.Trim())),
         !row.is_of_moves ? null : Fields.optional_choice("Max formula", formulas, row.max,
                                                          put<string?>(Resources.MAX)),
         !row.is_of_moves ? null : Fields.optional_choice("Raises", roles, row.raises, put<string?>(Resources.RAISES)),
         Fields.optional_choice("Persist", roles, row.persist, put<string?>(Resources.PERSIST), REFILL),
         row.is_of_moves ? null : Fields.choice("Empty", [Resources.NO_EMPTY, Resources.FAINT], row.empty,
                                                put<string>(Resources.EMPTY)),
         Fields.expression("Regen", row.regen, text => set(row.name, Resources.REGEN, regen(text)), formulas) with
         {
            tip = $"a whole number from {Resources.LOWEST_REGEN} to {Resources.HIGHEST_REGEN} (the engine's " +
                  "REGEN_RANGE) or a named formula of (value, max); none: no regen",
         }));

      Action<T> put<T>(string key) => value => set(row.name, key, value);
   }

   private static object? regen(string text)
   {
      return text.Length == 0 ? null : Fields.typed(text) is long number ? number : text;
   }

   private static string budget(BattleProject battle, List<ResourceRow> rows)
   {
      int moves = rows.Count(one => one.is_of_moves);
      IEnumerable<string> parts = battle.targets().Select(
         target => $"{rows.Count - moves}/{Resources.most(Resources.BATTLER, [target])} battler, " +
                   $"{moves}/{Resources.most(Resources.MOVE, [target])} move ({target})");
      return string.Join("; ", parts.Append($"{Resources.formula_count(battle)}/{ResourceChecks.MAX_FORMULAS} " +
                                            $"formulas"));
   }
}
