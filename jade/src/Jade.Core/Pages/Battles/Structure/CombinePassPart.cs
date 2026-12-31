using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What a combination's result takes over from its inputs: moves and other lists.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class CombinePassPart(BattlePanel panel)
{
   private const string SET = "Set combination method";
   private const string SOURCE = "Combination source";
   private const string SET_LIST = "Combination list";
   private const string ANY_INPUT = "every input";
   private const string AS_MANY = "as many as fit";
   private const string MOVES = "moves";
   private const string LISTS = "lists";
   private const long MAX_MOVE_LIMIT = 16;
   private const int USED_COLUMN = 1;
   private const int LIMIT_COLUMN = 2;
   private const int ALL_COLUMN = 3;
   private const int FROM_COLUMN = 4;

   private readonly RowPart rows = new(panel, "combination lists");
   private string tab = MOVES;

   private BattleProject project => panel.project;

   /// <summary>The moves and the lists.</summary>
   public Tabs node(BattleProject battle, string method, JsonObject one)
   {
      return new Tabs([new Tab(MOVES, "Moves"), new Tab(LISTS, "Other lists")], tab, picked =>
      {
         tab = picked;
         panel.refresh();
      }, tab == MOVES ? moves(method, one) : lists(battle, method, one)) { key = "passed" };
   }

   private Column moves(string method, JsonObject one)
   {
      JsonObject given = one.child(CombineWords.MOVES) ?? [];
      List<string> from = [ANY_INPUT, .. CombineWords.record_roles(one)];
      List<JsonObject> sources = CombineWords.sources(one);
      return Fields.column(
         Fields.row(
            Fields.choice("Chooser", CombineCompiler.CHOOSERS,
                          given.text(CombinePasses.CHOOSER) ?? CombineCompiler.CHOOSERS[0], who => panel.edit(
                             SET, () => CombinePasses.set_moves(project, method, null, who))),
            Fields.optional("Limit", given.get(CombinePasses.LIMIT), 0, MAX_MOVE_LIMIT, limit => panel.edit(
               SET, () => CombinePasses.set_moves(project, method, limit ?? 0)), "move slots")),
         new Check("The result's own moves fill the slots left", given.get(CombinePasses.FILL) is not false,
                   is_on => panel.edit(SET, () => CombinePasses.set_moves(project, method, null, null, is_on))),
         new Check("Learn the chosen moves after the result's own (push the first out when full)",
                   given.get(CombinePasses.PUSH) is true, is_on => panel.edit(
                      SET, () => CombinePasses.set_moves(project, method, null, null, null, is_on))),
         new Label("Sources, in order (candidates gathered for the chooser)"),
         new Table(
            [
               new TableColumn("Source"), new TableColumn("Used", CellKind.Check),
               new TableColumn("Limit (0: none)", CellKind.Text), new TableColumn("All", CellKind.Check),
               new TableColumn("From", CellKind.Choice) { options = from },
            ],
            CombineLists.MOVE_SOURCES.Select(IReadOnlyList<TableCell> (kind) =>
            {
               JsonObject? source = sources.FirstOrDefault(entry => entry.text(CombinePasses.KIND) == kind);
               bool is_there = source is not null;
               return
               [
                  kind, Fields.ticked(is_there && source!.get(CombinePasses.ON) is not false),
                  new TableCell($"{source?.integer(CombinePasses.LIMIT, 0) ?? 0}") { enabled = is_there },
                  new TableCell(Fields.ticked(source?.get(CombinePasses.ALL) is true)) { enabled = is_there },
                  new TableCell(source?.text(CombinePasses.FROM) ?? ANY_INPUT) { enabled = is_there },
               ];
            }).ToList())
         {
            key = "move sources",
            commit = (row, column, text) => change_source(method, one, CombineLists.MOVE_SOURCES[row], column, text),
         });
   }

   private void change_source(string method, JsonObject one, string kind, int column, string text)
   {
      JsonObject source = CombineWords.sources(one).FirstOrDefault(
         entry => entry.text(CombinePasses.KIND) == kind) ?? [];
      bool is_used = column == USED_COLUMN ? text == Fields.TICKED : source.get(CombinePasses.ON) is not false;
      long limit = column == LIMIT_COLUMN ? Fields.typed(text) ?? 0 : source.integer(CombinePasses.LIMIT, 0);
      bool takes_all = column == ALL_COLUMN ? text == Fields.TICKED : source.get(CombinePasses.ALL) is true;
      string? from = column == FROM_COLUMN ? text : source.text(CombinePasses.FROM);

      if (is_used)
      {
         panel.edit(SOURCE, () => CombinePasses.set_source(project, method, kind, true, limit, takes_all,
                                                           from == ANY_INPUT ? null : from));
      }
      else if (source.Count > 0)
      {
         panel.edit(SOURCE, () => CombinePasses.remove_source(project, method, kind));
      }
   }

   private Column lists(BattleProject battle, string method, JsonObject one)
   {
      List<JsonObject> given = CombineWords.lists(one);
      int? now = rows.picked(given.Count);

      string role_of(int index) => given[index].text(CombineWords.ROLE) ?? "";

      return Fields.column(
         rows.node([new TableColumn("List")],
                   given.Select(IReadOnlyList<TableCell> (list) => [CombinePasses.describe(list)]),
                   new RowActions
                   {
                      remove = index => panel.edit("Remove combination list",
                                                   () => CombinePasses.remove_list(project, method, role_of(index))),
                      move = (index, by) => panel.edit("Move combination list", () => CombinePasses.move_list(
                         project, method, role_of(index), by)),
                      add_text = "Add...", add = () => ask_list(battle, method, given),
                   }),
         now is int at ? list_form(battle, method, one, given[at], role_of(at)) : null);
   }

   private void ask_list(BattleProject battle, string method, List<JsonObject> given)
   {
      HashSet<string?> used = given.SelectMany(
         list => new[] { list.text(CombineWords.ROLE), list.text(CombineWords.AMOUNTS) }).ToHashSet();
      panel.ask_one("Add list", "What the creatures store:",
                    CombinePasses.roles(battle).Keys.Where(role => !used.Contains(role)).ToList(),
                    role => panel.edit("Add combination list", () => CombinePasses.add_list(project, method, role)));
   }

   private Column list_form(BattleProject battle, string method, JsonObject one, JsonObject list, string role)
   {
      void set(string part, object? value)
      {
         panel.edit(SET_LIST, () => CombinePasses.set_list(project, method, role, part, value));
      }

      bool is_per_stat = RecordLayout.PER_STAT_ROLES.Contains(role);
      (string values, string places) = (CombineLists.LIST_ENTRIES[0], CombineLists.LIST_ENTRIES[1]);
      string entries = list.text(CombinePasses.ENTRIES) ?? (is_per_stat ? places : values);
      List<string> amounts = CombinePasses.amount_roles(battle, role);
      long most = CombinePasses.roles(battle).TryGetValue(role, out int count) ? count
         : list.integer(CombinePasses.LIMIT, 0);
      return Fields.column(
         new Label(role, TextStyle.Heading),
         Fields.row(
            Fields.choice("Holds", is_per_stat ? [places] : [values, places], entries,
                          text => set(CombinePasses.ENTRIES, text)) with
            { tip = "values: a list of values, 0 is an empty one; places: one amount per place" },
            Fields.optional_choice("Amounts beside", amounts, list.text(CombineWords.AMOUNTS),
                                   text => set(CombineWords.AMOUNTS, text)) with
            { enabled = amounts.Count > 0 && entries == values },
            Fields.optional_choice("From", CombineWords.record_roles(one), list.text(CombinePasses.FROM),
                                   text => set(CombinePasses.FROM, text), ANY_INPUT)),
         Fields.row(
            Fields.choice("Chooser", CombineCompiler.CHOOSERS,
                          list.text(CombinePasses.CHOOSER) ?? CombineCompiler.CHOOSERS[0],
                          text => set(CombinePasses.CHOOSER, text)),
            Fields.optional("Limit", list.get(CombinePasses.LIMIT), 0, most,
                            limit => set(CombinePasses.LIMIT, limit ?? 0), AS_MANY)),
         new Check("The result's own entries stay in the room left", list.get(CombinePasses.FILL) is not false,
                   is_on => set(CombinePasses.FILL, is_on)),
         Fields.expression("Amount", list.get(CombineWords.AMOUNT), text => set(CombineWords.AMOUNT, text)) with
         {
            placeholder = "(entry.best) e.g. (entry.sum + result.level) / 2",
            tip = $"Reads {string.Join(", ", ValueScope.ENTRY_PARTS.Select(part => $"entry.{part}"))} besides the " +
                  "inputs and the result; 0 or less leaves a value out",
         },
         new TextField("Names", CombinePasses.names_text(list.get(CombinePasses.NAMES)),
                       text => set(CombinePasses.NAMES, CombinePasses.read_names(text)))
         { placeholder = $"{string.Join(", ", CombinePasses.name_words)}, or names, comma separated" });
   }
}
