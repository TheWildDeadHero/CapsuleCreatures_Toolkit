using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The tables of a combination method: groups of the inputs give a group of the result.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class CombineTablePart(BattlePanel panel)
{
   private const string SET = "Combination table";
   private const string ADD = "Add combination table";
   private const double GRID_HEIGHT = 340;

   private string? shown;

   private BattleProject project => panel.project;

   /// <summary>The tables.</summary>
   public Column node(BattleProject battle, string method, JsonObject one)
   {
      List<string> names = CombineWords.tables(one).Select(table => table.name).ToList();
      shown = shown is not null && names.Contains(shown) ? shown : names.FirstOrDefault();
      JsonObject? table = shown is string name ? CombineRules.table_of(one, name) : null;
      return Fields.column(
         Fields.row(
            Fields.choice("Table", names, shown, picked =>
            {
               shown = picked;
               panel.refresh();
            }),
            table is null ? null : Fields.choice(
               "key", [CombineCompiler.TYPE, .. SpeciesFields.names(battle).Where(
                          field => CombineRules.key_values(battle, field).Count > 0)],
               table.text(CombineWords.KEY),
               key => panel.edit(SET, () => CombineRules.set_table(project, method, shown!, key))),
            table is null ? null : new Check("Symmetric", table.get(CombineRules.SYMMETRIC) is not false,
                                             is_on => panel.edit(SET, () => CombineRules.set_table(
                                                project, method, shown!, null, is_on))),
            new Button("Add...", () => panel.ask_name(ADD, "", added => add(method, added), "Name (lower case):"))
            { tip = "A table keyed by the first type" },
            new Button("Rename...", () => panel.ask_name("Rename combination table", shown!,
                                                         made => rename(method, made), "New name:"))
            { enabled = shown is not null },
            new Button("Remove", () => panel.edit("Remove combination table",
                                                  () => CombineRules.remove_table(project, method, shown!)))
            { enabled = shown is not null, tip = "Remove it (refused while a rule names it)" }),
         table is null ? null : grid(battle, method, shown!, table));
   }

   private void add(string method, string name)
   {
      if (panel.edit(ADD, () => CombineRules.add_table(project, method, name, CombineCompiler.TYPE)))
      {
         shown = name;
         panel.refresh();
      }
   }

   private void rename(string method, string name)
   {
      if (panel.edit("Rename combination table", () => CombineRules.rename_table(project, method, shown!, name)))
      {
         shown = name;
         panel.refresh();
      }
   }

   private Table grid(BattleProject battle, string method, string name, JsonObject table)
   {
      List<string> values = CombineRules.key_values(battle, table.text(CombineWords.KEY));
      Dictionary<(object?, object?), object?> cells = [];

      foreach ((object? row, object? column, object? result) in CombineRules.cells(table))
      {
         cells[(row, column)] = result;
      }

      bool is_symmetric = table.get(CombineRules.SYMMETRIC) is not false;

      string text_of(string row, string column)
      {
         return Fields.shown(cells.GetValueOrDefault((row, column)) ??
                             (is_symmetric ? cells.GetValueOrDefault((column, row)) : null));
      }

      return new Table(
         [new TableColumn(""), .. values.Select(value => new TableColumn(value, CellKind.Choice)
                                                { options = ["", .. values] })],
         values.Select(IReadOnlyList<TableCell> (row) =>
                          [row, .. values.Select(column => new TableCell(text_of(row, column)))]).ToList())
      {
         key = "combination table", height = GRID_HEIGHT,
         commit = (row, column, text) =>
         {
            if (column > 0)
            {
               panel.edit("Combination cell", () => CombineRules.set_cell(
                  project, method, name, values[row], values[column - 1], text.Trim().Length > 0 ? text.Trim() : null));
            }
         },
      };
   }
}
