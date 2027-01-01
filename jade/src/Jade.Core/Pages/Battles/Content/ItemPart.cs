using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The items: pocket, price, use and what using them does.</summary>
internal sealed class ItemPart
{
   private const long NEW_BONUS = 10;
   private const int LOGIC_LINES = 8;
   private readonly PassivesItemsPanel panel;

   /// <summary>Makes the part.</summary>
   public ItemPart(PassivesItemsPanel panel)
   {
      this.panel = panel;
      holder = new HolderPart(panel, BattleKinds.ITEMS);
   }

   /// <summary>What items share with passives.</summary>
   public HolderPart holder { get; }

   /// <summary>The items beside the picked one's fields.</summary>
   public Node node(BattleProject battle)
   {
      return holder.entries.beside(battle, name => Fields.column(
         holder.form(battle, name), bag(battle, name), logic(battle, name)));
   }

   private Group bag(BattleProject battle, string name)
   {
      ItemRow row = Inventory.fields_of(battle, name);
      return Fields.group("Bag and use",
         Fields.row(
            Fields.optional_choice("Pocket", Pockets.names(battle), row.pocket, value => set(Inventory.POCKET, value)),
            Fields.number("Price", row.price, 0, InventoryCompiler.MAX_PRICE, value => set(Inventory.PRICE, value)),
            Fields.choice("Use", InventoryCompiler.ITEM_USES, row.use, value => set(Inventory.USE, value)),
            Fields.choice("Target", InventoryCompiler.ITEM_TARGETS, row.target, value => set(Inventory.TARGET, value))),
         Fields.row(
            new Check("Key item", row.is_key, value => set(Inventory.KEY, value)) { tip = "Never consumed or sold" },
            new Check("Consumed", row.is_consumed, value => set(Inventory.CONSUMED, value)),
            new Check("Holdable", row.is_holdable, value => set(Inventory.HOLDABLE, value)),
            new Check("Allows eggs", row.allows_eggs, value => set(Inventory.EGGS, value))));

      void set(string field, object? value)
      {
         panel.edit($"Item {field}", () => Inventory.set(battle, name, field, value));
      }
   }

   private Group logic(BattleProject battle, string name)
   {
      Dictionary<string, string?> hooks = Inventory.use_logic(battle, name);
      string use = Inventory.fields_of(battle, name).use;
      List<string> needed = Inventory.hooks_of(use);
      string head = $"# use {use}: " + (needed.Count > 0 ? string.Join(", ", needed.Select(one => $"on {one}"))
                                           : "no use logic");
      return Fields.group("Use logic",
         new TextField(null, string.Join("\n\n", hooks.Select(one => one.Value ?? $"# no `on {one.Key}` handler")
                                                      .Prepend(head)), _ => { })
         {
            read_only = true, mono = true, lines = LOGIC_LINES, key = "use logic",
         },
         Fields.row(hooks.Select(one => new Button($"Add {one.Key}", () => panel.edit(
            "Add use logic", () => Inventory.add_use(battle, name, one.Key)))
         {
            enabled = one.Value is null,
            tip = $"Write `on {one.Key} {{ fail; }}` into the item's logic (its use grows to cover it)",
         })),
         recruit(battle, name), field_effect(battle, name));
   }

   private Row recruit(BattleProject battle, string name)
   {
      (string bonus, string? rate)? call = Recruit.call_of(battle, name);
      bool is_stated = Recruit.is_stated(battle);
      string info = call is (string given, _)
         ? $"recruits with bonus {given}{(is_stated ? "" : " (no recruit rules yet: Structure > Recruit)")}"
         : $"does not recruit{(is_stated ? "" : " (no recruit rules: Structure > Recruit)")}";
      return Fields.row(
         Fields.number("Recruit bonus", call is (string text, _) ? Fields.typed(text) : null, 0, Recruit.MAX_BONUS, set)
            with { tip = "The bonus the item passes the ruleset's recruit_odds pipeline" },
         call is null ? new Button("Recruit", () => set(NEW_BONUS))
         {
            tip = "The item recruits the battler it is used on (use_battle; battle use, target battler)",
         } : null,
         new Label(info));

      void set(long bonus) => panel.edit("Recruit logic", () => Recruit.set_call(battle, name, bonus));
   }

   private Row field_effect(BattleProject battle, string name)
   {
      List<string> names = FieldEffects.LIST.names(battle);
      (string effect, string amount)? started = FieldEffects.of_item(battle, name);
      long count = started is (_, string text) && Fields.typed(text) is long typed ? typed
         : FieldEffects.DEFAULT_AMOUNT;
      string unit = FieldEffects.rows(battle).FirstOrDefault(one => one.name == started?.effect)?.unit ?? "";
      string info = started is (string effect, string amount)
         ? $"starts {effect} for {amount} {unit}".TrimEnd()
         : names.Count > 0 ? "starts none" : "no field effects (Structure > Field effects)";
      return Fields.row(
         names.Count == 0 ? null : Fields.choice("Field effect", names, started?.effect, wanted => set(wanted, count)),
         started is null ? null : Fields.number("for", count, 1, FieldEffects.MAX_AMOUNT,
                                                amount => set(started.Value.effect, amount)),
         new Label(info));

      void set(string wanted, long amount)
      {
         panel.edit("Item field effect", () => FieldEffects.set_of_item(battle, name, wanted, amount));
      }
   }
}
