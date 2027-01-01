using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The record: what the engine stores of a creature.</summary>
internal sealed class RecordPanel : BattlePanel
{
   private const string NOTE =
      "The creature record in order. Engine roles (grey) have fixed IDs; some let the layout choose their width. " +
      "Custom " +
      "roles are fields the engine stores and scripts read and write; their ID is 0x80 + their place among the " +
      "custom " +
      "roles. Untick Stored to compute a custom role on read from its derived or constant generation entry (no " +
      "record bits; its ID after the stored ones).";

   private const string STORED_TIP =
      "Stored in the record; untick to compute it on read from its derived or constant generation entry (no record " +
      "bits, not in the hash or the transfer)";

   private const long NEW_WIDTH = 8;
   private const int NAME = 1;
   private const int WIDTH = 3;
   private const int COUNT = 4;
   private const int DEFAULT = 6;
   private const int STORED = 7;
   private const string UNSTORED = "computed on read";

   private static readonly Dictionary<CountRule, string> count_from = new()
   {
      [CountRule.One] = "1", [CountRule.Stat] = "stats", [CountRule.Move] = "move slots", [CountRule.Chosen] = "chosen",
      [CountRule.Retired] = "chosen",
   };

   private readonly RowPart roles;
   private readonly TransferDefaultsPart defaults;
   private readonly DerivedPart derived;
   private readonly TransferPart transfer;
   private string tab = "derived";

   /// <summary>Makes the panel.</summary>
   public RecordPanel(BattlePage page) : base(page)
   {
      roles = new RowPart(this, "roles");
      (defaults, derived, transfer) = (new TransferDefaultsPart(this), new DerivedPart(this), new TransferPart(this));
   }

   /// <inheritdoc/>
   public override string id => "record";

   /// <inheritdoc/>
   public override string title => "Record";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<RoleRow> rows = Record.rows(battle);
      LayoutReport report = RecordTransfer.report(battle, battle.targets());
      return new Scroll(Fields.column([
         Fields.note(NOTE), settings(battle), .. budget(report), table(battle, rows),
         new Tabs([new Tab("defaults", "Transfer defaults"), new Tab("derived", "Derived preview"),
                   new Tab("transfer", "Transfer preview")], tab, picked =>
         {
            tab = picked;
            refresh();
         }, tab switch
         {
            "defaults" => defaults.node(battle),
            "transfer" => transfer.node(battle),
            _ => derived.node(battle),
         }) { key = "previews" }]));
   }

   private Row settings(BattleProject battle)
   {
      List<string> targets = battle.targets();
      long most_party = Math.Max(Record.max_party_size(targets), Record.party_size(battle));
      return Fields.row(
         Fields.number($"Creatures per {word("party")}", Record.party_size(battle), 1, most_party,
                       value => edit("Party size", () => Record.set_party_size(project, value, targets))) with
         { tip = $"At most {Record.max_party_size(targets)} on {string.Join(", ", targets)}" },
         Fields.number("Move slots", Record.move_slots(battle), 1, LayoutCompiler.MAX_MOVE_SLOTS,
                       value => edit("Move slots", () => Record.set_move_slots(project, value))) with
         { tip = $"At most {LayoutCompiler.MAX_MOVE_SLOTS} (the engine's)" });
   }

   private static IEnumerable<Node?> budget(LayoutReport report)
   {
      yield return new Label("Record bytes per target: " + string.Join(", ", report.budgets.Select(
         one => $"{one.platform.ToUpperInvariant()} {one.used} / {one.most}")),
         report.budgets.Any(one => one.used > one.most) ? TextStyle.Error : TextStyle.Normal) { key = "budget" };
      yield return new Label(report.hash is uint hash
         ? $"Layout hash {RecordTransfer.hash_text(hash)} · {report.bytes} bytes ({report.bits} bits used)"
         : "Layout hash: ? (the layout does not compile)", TextStyle.Muted) { selectable = true };

      if (report.is_hash_changed)
      {
         yield return new Label($"The layout hash differs from the saved file's " +
                                $"({RecordTransfer.hash_text(report.saved_hash)}): old saves won't load with this " +
                                $"layout.",
                                TextStyle.Error);
      }

      foreach (string problem in report.problems.Append(report.problem).OfType<string>())
      {
         yield return new Label(problem, TextStyle.Error);
      }
   }

   private Node table(BattleProject battle, List<RoleRow> rows)
   {
      RecordLayout? layout = Record.compile(battle).layout;
      List<string> free = Record.free_roles(battle);
      int? after = roles.picked(rows.Count) + 1;
      return roles.node(
         [
            new TableColumn("ID"), new TableColumn("Role", CellKind.Text), new TableColumn("Kind"),
            new TableColumn("Width", CellKind.Text), new TableColumn("Count", CellKind.Text),
            new TableColumn("Count from"),
            new TableColumn("Default", CellKind.Text), new TableColumn("Stored", CellKind.Check) { tip = STORED_TIP },
            new TableColumn("Bits"), new TableColumn("Bit offset"), new TableColumn("Transfer keys"),
         ],
         rows.Select(row => cells(battle, row, layout)),
         new RowActions
         {
            commit = (row, column, text) => change(rows[row], column, text.Trim()), add_text = "Add engine role...",
            add = () => ask_one("Add role", "Engine role:", free,
                                name => edit("Add role", () => Record.add_engine_role(project, name, after))),
            full = free.Count > 0 ? null : "The record has every engine role",
            remove = row => start(() => remove(rows[row])),
            move = (row, by) => edit("Move role", () => Record.move(project, rows[row].name, by)),
            more = row => [new Button("Add custom role...", () => ask_name(
               "Add custom role", "", name => add_custom(name, row), "Lower-case name, e.g. met_level:"))],
         });
   }

   private static IReadOnlyList<TableCell> cells(BattleProject battle, RoleRow row, RecordLayout? layout)
   {
      TextStyle style = row.is_custom ? TextStyle.Normal : TextStyle.Muted;
      int? offset = layout is null || !row.is_stored || row.id is null ? null
         : row.is_custom ? layout.custom.FirstOrDefault(one => one.name == row.name)?.offset
            : layout.offsets[row.id.Value];
      return
      [
         new TableCell(row.id is int id ? $"0x{id:X2}" : "?") { style = style },
         new TableCell(row.name)
         {
            style = style, enabled = row.is_custom,
            tip = row.is_required ? "Every battle needs this role"
               : row.is_stored ? null : "Computed on read from its generation entry: no record bits",
         },
         new TableCell(row.kind) { style = style },
         new TableCell(Fields.shown(row.width))
         {
            enabled = row.can_set_width,
            tip = row.can_set_width ? $"1-{row.max_width} bits" : row.is_custom ? null : "Fixed by the engine",
         },
         new TableCell(Fields.shown(row.count))
         {
            enabled = row.can_set_count, tip = row.can_set_count ? $"1-{row.max_count} elements" : null,
         },
         row.rule is CountRule rule ? count_from[rule] : row.is_custom ? "chosen" : "?",
         new TableCell(Fields.shown(row.usual)) { enabled = row.is_custom },
         new TableCell(Fields.ticked(row.is_stored)) { enabled = row.is_custom },
         row.is_stored ? Fields.shown(row.bits) : UNSTORED,
         row.is_stored ? Fields.shown((long?)offset) : UNSTORED, RecordTransfer.text_of(battle, row),
      ];
   }

   private void change(RoleRow row, int column, string text)
   {
      if (column == STORED)
      {
         start(() => store(row, text == Fields.TICKED));
      }
      else if (column == NAME)
      {
         start(() => rename(row.name, text));
      }
      else
      {
         string key = column switch { WIDTH => Record.WIDTH, COUNT => Record.COUNT, DEFAULT => Record.DEFAULT,
                                     _ => "" };
         long? value = RecordValues.number_of(text);

         if (value is null && text.Length > 0)
         {
            report($"{key}: a whole number");
         }
         else if (key.Length > 0)
         {
            edit($"Role {key}", () => Record.set(project, row.name, key, value));
         }
      }
   }

   private async Task store(RoleRow row, bool is_stored)
   {
      string what = is_stored ? "Store" : "Unstore";

      if (await may_change(row.name, what, first_moved(row, is_stored)))
      {
         edit("Role stored", () => Record.set_stored(project, row.name, is_stored));
      }

      refresh();
   }

   private async Task rename(string old, string name)
   {
      if (name.Length > 0 && name != old && await may_change(old, "Rename", null))
      {
         edit("Rename role", () => Record.rename(project, old, name));
      }

      refresh();
   }

   private async Task remove(RoleRow row)
   {
      if (await may_change(row.name, "Remove", first_moved(row, false)))
      {
         edit("Remove role", () => Record.remove(project, row.name));
      }
   }

   // Scripts that name a role no longer compile when it goes, gets another name or another number.
   private async Task<bool> may_change(string name, string what, int? first_moved)
   {
      List<string> users = RoleScripts.users(project, name, first_moved);

      if (users.Count == 0)
      {
         return true;
      }

      string shown = string.Join("\n", users.Take(Given.SHOWN_USERS)) + (users.Count > Given.SHOWN_USERS ? "\n..."
                                                                         : "");
      return await host.confirm($"{what} role", $"Field scripts use the role {JsonText.repr(name)}; they will no " +
                                                $"longer compile:\n\n{shown}\n\n{what} it anyway?", what);
   }

   // The first number that another role gets.
   private int? first_moved(RoleRow row, bool is_stored)
   {
      if (!row.is_custom || !is_stored)
      {
         return row.is_custom ? row.id : null;
      }

      return RecordLayout.FIRST_CUSTOM +
             Record.rows(project).TakeWhile(one => one.name != row.name).Count(one => one.is_custom && one.is_stored);
   }

   private void add_custom(string name, int? after)
   {
      if (edit("Add custom role", () => Record.add_custom_role(project, name, NEW_WIDTH, null, null, after + 1)))
      {
         roles.pick(after + 1 ?? 0);
         refresh();
      }
   }
}
