using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The categories of moves and what decides a move's category.</summary>
internal sealed class CategoriesPanel : BattlePanel
{
   private const string NOTE =
      "A category's damage attacks with its offense stat against the target's defense stat (a category without them " +
      "deals no formula damage). A move names its category (default: the first), or its type decides a damaging " +
      "move's category.";

   private const string MODE_TIP =
      "By type: each type takes its moves' most common damaging category (a damaging move of another one takes its " +
      "type's); by move: every move keeps its category";

   private const string HIT_TIP =
      "A move whose type changes when it is used: the category follows the type it hits with (the structure's " +
      "hit_category_by_type; each type starts with its moves' most common damaging category)";

   private static readonly Dictionary<string, string> mode_texts = new()
   {
      [Categories.BY_MOVE] = "the move (each move names its category)",
      [Categories.BY_TYPE] = "its type (category_by_type)",
   };

   private readonly RowPart categories;

   /// <summary>Makes the panel.</summary>
   public CategoriesPanel(BattlePage page) : base(page) => categories = new RowPart(this, "categories");

   /// <inheritdoc/>
   public override string id => "categories";

   /// <inheritdoc/>
   public override string title => "Categories";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<CategoryRow> rows = Categories.rows(battle);
      List<string> damaging = Categories.damaging(battle);
      string mode = Categories.mode(battle);
      return new Scroll(Fields.column(
         Fields.note(NOTE), new Label($"{rows.Count}/{Categories.MOST} categories", rows.Count > Categories.MOST
                                         ? TextStyle.Error : TextStyle.Muted),
         table(battle, rows),
         Fields.choice("A damaging move's category comes from", mode_texts.Values, mode_texts[mode],
                       text => edit("Category mode", () => Categories.set_mode(
                          project, mode_texts.First(one => one.Value == text).Key))) with { tip = MODE_TIP },
         mode == Categories.BY_TYPE
            ? types("Category by type: a damaging move takes its type's category (a status move still names its own)",
                    Categories.type_rows(battle), damaging,
                    (type, name) => edit("Type category", () => Categories.set_type(project, type, name))) : null,
         new Check("A hit whose type is not its move's own (the move_type point changed it) takes that type's category",
                   Categories.hit_table(battle) is not null,
                   is_on => edit("Hit categories", () => Categories.set_hit(project, is_on))) { tip = HIT_TIP },
         Categories.hit_table(battle) is null ? null
            : types("Hit categories", Categories.hit_rows(battle), damaging,
                    (type, name) => edit("Hit type category", () => Categories.set_hit_type(project, type, name)))));
   }

   private Node table(BattleProject battle, List<CategoryRow> rows)
   {
      const int DAMAGING = 2, OFFENSE = 3, DEFENSE = 4;
      List<string> stats = Stats.rows(battle).Where(one => !one.pool).Select(one => one.name).ToList();
      return categories.node(
         [
            new TableColumn("#"), new TableColumn("Name", CellKind.Text), new TableColumn("Damaging", CellKind.Check),
            new TableColumn("Offense", CellKind.Choice) { options = stats },
            new TableColumn("Defense", CellKind.Choice) { options = stats }, new TableColumn("Moves"),
            new TableColumn("Self-hit"),
         ],
         rows.Select(IReadOnlyList<TableCell> (one) =>
         [
            Fields.shown((long)one.index), one.name, Fields.ticked(one.is_damaging),
            new TableCell(one.offense ?? "") { enabled = one.is_damaging },
            new TableCell(one.defense ?? "") { enabled = one.is_damaging }, Fields.shown((long)one.moves),
            one.is_self_hit ? "yes" : "",
         ]),
         new RowActions
         {
            commit = (row, column, text) =>
            {
               CategoryRow one = rows[row];

               if (column is not (DAMAGING or OFFENSE or DEFENSE))
               {
                  edit("Rename category", () => BattleEntries.rename(project, BattleKinds.CATEGORIES, one.name,
                                                                     text.Trim()));
                  return;
               }

               bool is_on = column != DAMAGING || text == Fields.TICKED;
               string? offense = column == OFFENSE ? text : one.offense ?? stats.FirstOrDefault();
               string? defense = column == DEFENSE ? text : one.defense ?? stats.FirstOrDefault();
               edit("Category damage", () => Categories.set_damage(project, one.name, is_on ? offense : null,
                                                                   is_on ? defense : null));
            },
            add_text = "Add...",
            add = () => ask_name("Add category", "", name => edit("Add category", () => Categories.add(project, name))),
            remove = row => edit("Remove category", () => Categories.remove(project, rows[row].name)),
            move = (row, by) => edit("Move category",
                                     () => BattleEntries.move(project, BattleKinds.CATEGORIES, rows[row].name, by)),
         });
   }

   private static Node types(string title, List<TypeCategoryRow> rows, List<string> damaging, Action<string,
                             string> set)
   {
      const double ROW_HEIGHT = 30;
      const int MOST_ROWS = 10;
      return Fields.column(new Label(title), new Table(
         [new TableColumn("Type"), new TableColumn("Category", CellKind.Choice) { options = damaging },
          new TableColumn("Damaging moves")],
         rows.Select(IReadOnlyList<TableCell> (one) => [one.type, one.category ?? "", Fields.shown((long)one.moves)])
             .ToList())
      {
         key = title, height = ROW_HEIGHT * (Math.Min(rows.Count, MOST_ROWS) + 1),
         commit = (row, _, text) => set(rows[row].type, text),
      });
   }
}
