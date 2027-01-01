using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>What a species turns into and when, and a trial of it.</summary>
/// <param name="panel">The species' panel.</param>
internal sealed class TransformsPart(BattlePanel panel)
{
   private const int INTO_COLUMN = 1;
   private const int WHEN_COLUMN = 2;
   private const int ITEM_COLUMN = 4;
   private const int ALSO_COLUMN = 5;
   private const string LEVEL = "level";

   private readonly RowPart rules = new(panel, "transformations");
   private readonly Dictionary<string, object?> context = [];
   private string trigger = GrowthCompiler.TRIGGERS[0];
   private string? item;
   private long level = 1;
   private string other_roles = "";

   /// <summary>The rules, the picked one's triggers and the trial.</summary>
   public Node node(BattleProject battle, string species)
   {
      List<TransformRow> rows = GrowthEdits.transforms(battle, species);
      List<string> all = battle.names(BattleKinds.SPECIES);
      TransformRow? now = rules.picked(rows.Count) is int at ? rows[at] : null;
      return Fields.column(
         rules.node(
            [
               new TableColumn("#"), new TableColumn("Becomes", CellKind.Choice) { options = all },
               new TableColumn("When", CellKind.Text)
               {
                  tip = "e.g. level >= 16, item == fire_stone, time_of_day == night",
               },
               new TableColumn("Looked at on"), new TableColumn("Held item used up", CellKind.Check),
               new TableColumn("Also", CellKind.Choice) { options = [Fields.NONE, .. all] },
            ],
            rows.Select(IReadOnlyList<TableCell> (one) =>
            [
               Fields.shown((long)one.index), one.into, one.when, string.Join(", ", one.triggers),
               Fields.ticked(one.takes_item), one.also ?? Fields.NONE,
            ]),
            new RowActions
            {
               commit = (row, column, text) => change(species, row, column, text), add_text = "Add...",
               add = () => panel.ask_one("Add transformation", "Becomes:", all, into => panel.ask_name(
                  "Add transformation", $"{LEVEL} >= 2", when => panel.edit(
                     "Add transformation", () => GrowthEdits.add_transform(panel.project, species, into, when)),
                  "When:")),
               remove = row => panel.edit("Remove transformation",
                                          () => GrowthEdits.remove_transform(panel.project, species, row)),
               move = (row, by) => panel.edit("Move transformation",
                                              () => GrowthEdits.move_transform(panel.project, species, row, by)),
            }),
         now is null ? null : triggers(now.on, wanted => panel.edit("Set transformation",
                                                                    () => GrowthEdits.set_transform(
            panel.project, species, now.index, GrowthEdits.ON, wanted))),
         trial(battle, species));
   }

   /// <summary>Checks for the triggers a rule is looked at on; none: found from its condition.</summary>
   public static Row triggers(List<string>? on, Action<JsonArray?> set)
   {
      return Fields.row([new Label("On (none: from the condition)"),
         .. GrowthCompiler.TRIGGERS.Select(name => new Check(name, on?.Contains(name) == true, is_on =>
         {
            List<string> wanted = GrowthCompiler.TRIGGERS.Where(one => one == name ? is_on : on?.Contains(one) == true)
                                                .ToList();
            set(wanted.Count > 0 ? new JsonArray(wanted) : null);
         }))]);
   }

   private void change(string species, int row, int column, string text)
   {
      (string field, object? value) = column switch
      {
         INTO_COLUMN => (GrowthEdits.INTO, (object?)text),
         WHEN_COLUMN => (GrowthEdits.WHEN, text.Trim()),
         ITEM_COLUMN => (GrowthEdits.TAKES_ITEM, text == Fields.TICKED),
         ALSO_COLUMN => (GrowthEdits.ALSO, text == Fields.NONE ? null : text),
         _ => ("", null),
      };

      if (field.Length > 0)
      {
         panel.edit("Set transformation", () => GrowthEdits.set_transform(panel.project, species, row, field, value));
      }
   }

   private Group trial(BattleProject battle, string species)
   {
      long most = LevelRules.most(battle);
      level = Math.Min(level, most);
      item = item is not null && battle.names(BattleKinds.ITEMS).Contains(item) ? item : null;
      return Fields.group("Preview",
         Fields.row([
            Fields.choice("on", GrowthCompiler.TRIGGERS, trigger, value => then(() => trigger = value)),
            Fields.optional_choice("item", battle.names(BattleKinds.ITEMS), item, value => then(() => item = value)),
            Fields.number(LEVEL, level, 1, most, value => then(() => level = value)),
            .. Transformation.contexts(battle).Select(context_field),
            new TextField("other roles", other_roles, text => then(() => other_roles = text))
            {
               placeholder = "friendship=220 stat_training.attack=4",
            }]),
         new Label(result(battle, species)) { selectable = true, key = "result" });
   }

   private Node context_field(ContextRow row)
   {
      if (row.values.Count == 0)
      {
         return Fields.number(row.name, context.GetValueOrDefault(row.name) as long? ?? row.usual, row.low, row.high,
                              value => then(() => context[row.name] = value));
      }

      string? now = context.GetValueOrDefault(row.name) as string;
      return Fields.choice(row.name, row.values, now is not null && row.values.Contains(now) ? now
                              : row.values.ElementAtOrDefault((int)row.usual),
                           value => then(() => context[row.name] = value));
   }

   private string result(BattleProject battle, string species)
   {
      try
      {
         JsonObject roles = GrowthTexts.assignments(other_roles);
         roles.TryAdd(LEVEL, level);
         JsonObject given = new(Transformation.contexts(battle).Where(one => context.ContainsKey(one.name))
                                              .Select(one => KeyValuePair.Create(one.name, context[one.name])));
         (GrowthChange? change, List<RuleRow> found) = GrowthEdits.preview(battle, species, roles, trigger, item,
                                                                           given);
         IEnumerable<string> lines = found.Select(
            one => $"{one.owner}: {one.when} {(one.holds ? "holds" : "does not hold")}" +
                   (one.listens ? "" : $" (not looked at on {trigger})"));
         return string.Join('\n', lines.Prepend($"{species} {GrowthChange.text_of(change)}"));
      }
      catch (DocumentError error)
      {
         return $"({error.Message})";
      }
   }

   private void then(Action change)
   {
      change();
      panel.refresh();
   }
}
