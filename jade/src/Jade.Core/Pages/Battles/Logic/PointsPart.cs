using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The points of the ruleset: where handlers change the values of its pipelines.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class PointsPart(PipelinesPanel panel)
{
   private const int HOLDER = 1;
   private const int SOURCES = 2;
   private const int LOWEST = 3;
   private const int HIGHEST = 4;

   private readonly RowPart rows = new(panel, "points");

   /// <summary>The table with its buttons.</summary>
   public Node node(BattleProject battle)
   {
      List<string> names = Pipelines.point_names(battle.ruleset);
      return Fields.column(
         Fields.note("Sources run in the order listed, then their handlers; the point's range clamps its result once " +
                     "at " +
                     "the end. Hover over Users to see what uses a point. Reserved point names (declare one to use " +
                     $"it) - {PipelineContracts.MOVE_TYPE_POINT}: {Pipelines.MOVE_TYPE_NOTE}"),
         rows.node(
            [
               new TableColumn("Point"), new TableColumn("Holder",
                                                         CellKind.Choice) { options = PipelineContracts.HOLDERS },
               new TableColumn("Sources (in order)", CellKind.Text)
               {
                  tip = "One of: " + string.Join(", ", Pipelines.point_sources),
               },
               new TableColumn("Lowest", CellKind.Text), new TableColumn("Highest", CellKind.Text),
               new TableColumn("Users"),
            ],
            names.Select(IReadOnlyList<TableCell> (name) => cells(battle, name)),
            new RowActions
            {
               commit = (row, column, text) => change(battle, names[row], column, text),
               add = () => panel.ask_name("Add point", "", name => edit("Add point", () => Pipelines.add_point(
                  battle.ruleset, name)), "Name (lower-case):"),
               add_text = "Add point...",
               remove = row => edit("Remove point", () => Pipelines.remove_point(battle, names[row])),
            }));
   }

   private static List<TableCell> cells(BattleProject battle, string name)
   {
      JsonObject point = Pipelines.point(battle.ruleset, name);
      JsonArray? range = point.array(Pipelines.RANGE);
      List<string> users = Pipelines.point_users(battle, name);
      return
      [
         new TableCell(name)
         {
            tip = name == PipelineContracts.MOVE_TYPE_POINT ? $"{name}: {Pipelines.MOVE_TYPE_NOTE}" : null,
         },
         point.text(Pipelines.HOLDER) ?? "user", string.Join(", ", point.texts(Pipelines.SOURCES)),
         Fields.shown(range?.ElementAtOrDefault(0)), Fields.shown(range?.ElementAtOrDefault(1)),
         new TableCell($"{users.Count}") { tip = users.Count > 0 ? string.Join('\n', users)
                                          : "Nothing uses this point" },
      ];
   }

   private void edit(string label, Action change)
   {
      panel.edit(label, () => panel.project.ruleset.edit(label, change));
   }

   private void change(BattleProject battle, string name, int column, string text)
   {
      if (column == HOLDER)
      {
         edit("Point holder", () => Pipelines.set_holder(battle.ruleset, name, text));
      }
      else if (column == SOURCES)
      {
         edit("Point sources", () => Pipelines.set_sources(battle.ruleset, name, Asked.names(text)));
      }
      else if (text.Trim().Length == 0)
      {
         panel.report("A point's range needs both ends.");
         panel.refresh();
      }
      else if (column is LOWEST or HIGHEST)
      {
         JsonArray range = Pipelines.point(battle.ruleset, name).array(Pipelines.RANGE) ?? [0L, 0L];
         JsonArray made = column == LOWEST ? [PipelinesPanel.end(text), range[1]]
            : [range[0], PipelinesPanel.end(text)];
         edit("Point range", () => Pipelines.set_range(battle.ruleset, name, made));
      }
   }
}
