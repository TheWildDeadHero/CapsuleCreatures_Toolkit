using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>The point handlers of an entry.</summary>
/// <param name="panel">The panel it is on.</param>
/// <param name="list">The entry's list.</param>
internal sealed class HandlersPart(BattlePanel panel, string list)
{
   private const int CODE_COLUMN = 1;
   private const char COMMENT = '#';
   private const string MANIFEST_TITLE = "Manifest point handlers";
   private const string LOGIC_TITLE = "Point handlers (effect logic)";

   private const string MANIFEST_NOTE =
      "Each runs at a ruleset point (the text after `point NAME` of a .ceffect point member); the entry's other " +
      "logic is on Logic > Effects.";

   private const string LOGIC_NOTE =
      "Each is a `point NAME` member of the entry's .ceffect logic (written into its logic block; a new block when " +
      "it has none) and runs at a ruleset point whose sources take this kind. The entry's other logic is on Logic > " +
      "Effects.";

   private readonly RowPart rows = new(panel, "point handlers");

   /// <summary>The handlers with their buttons.</summary>
   public Node node(BattleProject battle, string name)
   {
      bool is_manifest = PointHandlers.IN_MANIFEST.Contains(list);
      string title = is_manifest ? MANIFEST_TITLE : LOGIC_TITLE;
      List<PointHandler> handlers;

      try
      {
         handlers = PointHandlers.of(battle, list, name);
      }
      catch (DocumentError error)
      {
         return new Group(title, new Label(error.Message, TextStyle.Error));
      }

      List<string> choices = PointHandlers.choices(battle, list);
      return new Group(title, new Column(
         Fields.note(is_manifest ? MANIFEST_NOTE : LOGIC_NOTE),
         rows.node(
            [
               new TableColumn("Point", CellKind.Choice) { options = choices },
               new TableColumn("Code (after point NAME)", CellKind.Text),
            ],
            handlers.Select(IReadOnlyList<TableCell> (one) =>
               [one.point, new TableCell(one_line(one.code)) { tip = one.code }]),
            new RowActions
            {
               commit = (row, column, text) => change(name, row, column == CODE_COLUMN ? null : text,
                                                      column == CODE_COLUMN ? text : null),
               add = () => panel.edit("Add point handler", () => PointHandlers.add(
                  panel.project, list, name, new PointHandler(choices[0], PointHandlers.NEW_CODE))),
               full = choices.Count > 0 ? null : "the ruleset has no point for this kind",
               remove = row => panel.edit("Remove point handler",
                                          () => PointHandlers.remove(panel.project, list, name, row)),
               move = (row, by) => panel.edit("Move point handler",
                                              () => PointHandlers.move(panel.project, list, name, row, by)),
            }))) { key = "handlers" };
   }

   private void change(string name, int row, string? point, string? code)
   {
      panel.edit(point is null ? "Point handler code" : "Point handler point",
                 () => PointHandlers.set(panel.project, list, name, row, point, code));
   }

   private static string one_line(string code)
   {
      return code.Contains(COMMENT) ? code
         : string.Join(' ', code.Split('\n').Select(line => line.Trim()).Where(line => line.Length > 0));
   }
}
