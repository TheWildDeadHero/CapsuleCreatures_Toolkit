using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The settings and the inputs of a combination method.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class CombineMethodPart(BattlePanel panel)
{
   private const string SET = "Set combination method";
   private const string SLOT = "Combination slot";
   private const string AS_METHOD = "as the method";
   private const int ROLE_COLUMN = 0;
   private const int REQUIRES_COLUMN = 1;
   private const int ITEMS_COLUMN = 2;
   private const int QUANTITY_COLUMN = 3;

   private readonly RowPart rows = new(panel, "combination slots");

   private BattleProject project => panel.project;

   /// <summary>The settings.</summary>
   public Column form(BattleProject battle, string name, JsonObject one, MethodRow row)
   {
      Choice choice(string label, IReadOnlyList<string> names, string value, Action<BattleProject, string, string> set)
      {
         return Fields.choice(label, names, value, chosen => panel.edit(SET, () => set(project, name, chosen)));
      }

      Check flag(string label, string key)
      {
         return new Check(label, one.get(key) is true,
                          is_on => panel.edit(SET, () => Combination.set_flag(project, name, key, is_on)));
      }

      void set_count(long low, long high)
      {
         panel.edit("Combination inputs", () => Combination.set_count(project, name, low, Math.Max(low, high)));
      }

      return Fields.column(
         new TextField("Label", row.label, text => panel.edit(SET, () => Combination.LIST.set_label(
            project, name, text.Trim(), Combination.LONGEST_LABEL))),
         Fields.row(choice("Kind", CombineCompiler.KINDS, row.kind, Combination.set_kind),
                    choice("Delivery", CombineCompiler.DELIVERIES, row.delivery, Combination.set_delivery)),
         Fields.row(choice("Inputs afterwards", CombineCompiler.AFTERWARDS, row.afterwards, Combination.set_afterwards),
                    choice("Their held items", CombineCompiler.HELD_ITEMS, row.held_items, Combination.set_held_items)),
         flag("Eggs may be inputs", Combination.EGGS),
         flag("Inputs may come out of the storage boxes", CombineCompiler.FROM_BOXES),
         Fields.row(
            Fields.number("Inputs", row.min, Combination.FEWEST_INPUTS, Combination.most_inputs,
                          low => set_count(low, row.max)),
            Fields.number("to", row.max, Combination.FEWEST_INPUTS, Combination.most_inputs,
                          high => set_count(row.min, high))),
         Fields.expression("Level", one.get(Combination.LEVEL),
                           text => panel.edit(SET, () => Combination.set_level(project, name, text))) with
         { placeholder = "e.g. level_avg, first.level + 1" },
         value(name, one, Combination.ODDS, "Odds (of 100)", "(none: always) e.g. 50 if same_species"),
         value(name, one, Combination.FEE, "Fee", "(none: free) e.g. result.level * 10"));
   }

   /// <summary>The inputs.</summary>
   public Node slots(BattleProject battle, string name, JsonObject one)
   {
      List<JsonObject> slots = CombineWords.slots(one);
      List<string> afterwards = [AS_METHOD, .. Combination.slot_afterwards(true)];
      return rows.node(
         [
            new TableColumn("Role", CellKind.Text)
            { tip = "The slot's name in expressions (ROLE.level) and in effect logic (input.ROLE)" },
            new TableColumn("Requires", CellKind.Text)
            { tip = "A condition over the creature given (empty: any creature)" },
            new TableColumn("Items", CellKind.Text)
            { tip = "What it takes from the bag: an item, several, or any (empty: a creature)" },
            new TableColumn("Quantity", CellKind.Text)
            { tip = "How many of the item: a number or an expression" },
            new TableColumn("Afterwards", CellKind.Choice)
            { tip = "What happens to this input", options = afterwards },
         ],
         slots.Select(IReadOnlyList<TableCell> (slot) =>
         {
            bool is_item = CombineWords.is_item_slot(slot);
            return
            [
               Fields.shown(slot.get(CombineWords.ROLE)),
               new TableCell(Fields.shown(slot.get(CombineWords.REQUIRES))) { enabled = !is_item },
               string.Join(", ", CombineWords.items(slot)),
               new TableCell(is_item ? Fields.shown(slot.get(CombineCompiler.QUANTITY, 1L)) : "") { enabled = is_item },
               Fields.shown(slot.get(CombineCompiler.AFTERWARDS_KEY, AS_METHOD)),
            ];
         }),
         new RowActions { commit = (row, column, text) => panel.edit(SLOT,
                                                                     () => change(name, row, column, text.Trim())) });
   }

   private void change(string name, int slot, int column, string text)
   {
      switch (column)
      {
         case ROLE_COLUMN:
            if (text.Length > 0)
            {
               Combination.rename_slot(project, name, slot, text);
            }

            break;
         case REQUIRES_COLUMN:
            Combination.set_slot_requires(project, name, slot, text);
            break;
         case ITEMS_COLUMN:
            Combination.set_slot_item(project, name, slot, text);
            break;
         case QUANTITY_COLUMN:
            Combination.set_slot_quantity(project, name, slot, text);
            break;
         default:
            Combination.set_slot_afterwards(project, name, slot, text == AS_METHOD ? null : text);
            break;
      }
   }

   private TextField value(string name, JsonObject one, string key, string label, string hint)
   {
      return Fields.expression(label, one.child(key)?.get(CombineWords.VALUE), text => panel.edit(
         SET, () => Combination.set_value(project, name, key, text))) with { placeholder = hint };
   }
}
