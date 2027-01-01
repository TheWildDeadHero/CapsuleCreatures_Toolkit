using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The steps on content: moves, species, items, parties and what belongs to them.</summary>
internal static class BattleContentSteps
{
   /// <summary>Adds the steps.</summary>
   public static void add(Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> steps)
   {
      steps["battle.migrate_forms"] = (p, a) => OldForms.migrate(p);
      steps["battle.migrate_flags"] = (p, a) => OldAiFlags.migrate(p);
      steps["battle.move_base_fields"] = (p, a) => BattleEntries.move_base_fields(p);
      steps["battle.add_entry"] = (p, a) => BattleEntries.add(p, a.text(0), a.text(1), a.word(2), a.flag(3));
      steps["battle.rename_entry"] = (p, a) => BattleEntries.rename(p, a.text(0), a.text(1), a.text(2));
      steps["battle.remove_entry"] = BattleSteps.plain((p, a) => BattleEntries.remove(p, a.text(0), a.text(1)));
      steps["battle.move_entry"] = (p, a) => BattleEntries.move(p, a.text(0), a.text(1), a.place(2));
      steps["battle.set_field"] = BattleSteps.plain((p, a) =>
         BattleEntries.set(p, a.text(0), a.text(1), a.text(2), a.value(3)));

      steps["species_growth.add_transform"] = BattleSteps.plain((p, a) =>
         GrowthEdits.add_transform(p, a.text(0), a.text(1), a.text(2), a.some_texts(3), a.flag(4), a.word(5)));
      steps["species_growth.remove_transform"] = BattleSteps.plain((p, a) =>
         GrowthEdits.remove_transform(p, a.text(0), a.place(1)));
      steps["species_growth.move_transform"] = BattleSteps.plain((p, a) =>
         GrowthEdits.move_transform(p, a.text(0), a.place(1), a.place(2)));
      steps["species_growth.set_transform"] = BattleSteps.plain((p, a) =>
         GrowthEdits.set_transform(p, a.text(0), a.place(1), a.text(2), a.value(3)));
      steps["species_growth.add_form"] = BattleSteps.plain((p, a) =>
         GrowthEdits.add_form(p, a.text(0), a.text(1), a.word(2), a.some_texts(3)));
      steps["species_growth.remove_form"] = BattleSteps.plain((p, a) =>
         GrowthEdits.remove_form(p, a.text(0), a.text(1)));
      steps["species_growth.rename_form"] = (p, a) => GrowthEdits.rename_form(p, a.text(0), a.text(1), a.text(2));
      steps["species_growth.set_form"] = BattleSteps.plain((p, a) =>
         GrowthEdits.set_form(p, a.text(0), a.text(1), a.text(2), a.value(3)));
      steps["species_growth.set_yield"] = BattleSteps.plain((p, a) =>
         GrowthEdits.set_yield(p, a.text(0), a.text(1), a.some(2)));

      steps["ai.add_profile"] = BattleSteps.plain((p, a) => AiEdits.add(p, a.text(0), a.word(1), a.at(2)));
      steps["ai.remove_profile"] = BattleSteps.plain((p, a) => AiEdits.remove(p, a.text(0)));
      steps["ai.rename_profile"] = (p, a) => AiEdits.rename(p, a.text(0), a.text(1));
      steps["ai.move_profile"] = BattleSteps.plain((p, a) => AiEdits.move(p, a.text(0), a.place(1)));
      steps["ai.set_default"] = BattleSteps.plain((p, a) => AiEdits.set_default(p, a.text(0)));
      steps["ai.set_party_profile"] = BattleSteps.plain((p, a) => AiEdits.set_of_party(p, a.text(0), a.word(1)));
      steps["ai.add_rule"] = BattleSteps.plain((p, a) =>
         AiEdits.add_rule(p, a.text(0), a.text(1), a.text(2), a.word(3), a.at(4)));
      steps["ai.remove_rule"] = BattleSteps.plain((p, a) => AiEdits.remove_rule(p, a.text(0), a.text(1), a.place(2)));
      steps["ai.move_rule"] = BattleSteps.plain((p, a) =>
         AiEdits.move_rule(p, a.text(0), a.text(1), a.place(2), a.place(3)));
      steps["ai.set_rule_arg"] = BattleSteps.plain((p, a) =>
         AiEdits.set_number(p, a.text(0), a.text(1), a.place(2), a.text(3), a.some(4)));
      steps["ai.set_rule_item"] = BattleSteps.plain((p, a) => AiEdits.set_item(p, a.text(0), a.place(1), a.text(2)));

      steps["holders.set_announce"] = BattleSteps.plain((p, a) =>
         PointHandlers.set_announced(p, a.text(0), a.text(1), a.flag(2)));
      steps["holders.add_handler"] = BattleSteps.plain((p, a) =>
         PointHandlers.add(p, a.text(0), a.text(1), new PointHandler(a.text(2), a.text(3)), a.at(4)));
      steps["holders.set_handler"] = BattleSteps.plain((p, a) =>
         PointHandlers.set(p, a.text(0), a.text(1), a.place(2), a.word(3), a.word(4)));
      steps["holders.remove_handler"] = BattleSteps.plain((p, a) =>
         PointHandlers.remove(p, a.text(0), a.text(1), a.place(2)));
      steps["holders.move_handler"] = BattleSteps.plain((p, a) =>
         PointHandlers.move(p, a.text(0), a.text(1), a.place(2), a.place(3)));
      steps["inventory.set_item_field"] = BattleSteps.plain((p, a) =>
         Inventory.set(p, a.text(0), a.text(1), a.value(2)));
      steps["inventory.add_use_handler"] = BattleSteps.plain((p, a) => Inventory.add_use(p, a.text(0), a.text(1)));
      steps["inventory.add_shop"] = BattleSteps.plain((p, a) => Inventory.add_shop(p, a.text(0)));
      steps["inventory.remove_shop"] = BattleSteps.plain((p, a) => Inventory.remove_shop(p, a.text(0)));
      steps["inventory.rename_shop"] = BattleSteps.plain((p, a) => Inventory.rename_shop(p, a.text(0), a.text(1)));
      steps["inventory.add_shop_item"] = BattleSteps.plain((p, a) =>
         Inventory.add_shop_item(p, a.text(0), a.text(1), a.at(2)));
      steps["inventory.remove_shop_item"] = BattleSteps.plain((p, a) =>
         Inventory.remove_shop_item(p, a.text(0), a.text(1)));

      steps["unowned_items.set_item"] = BattleSteps.plain((p, a) =>
         UnownedItemEdits.set(p, a.text(0), a.text(1), a.value(2)!));
      steps["unowned_items.remove_item"] = BattleSteps.plain((p, a) =>
         UnownedItemEdits.remove(p, a.text(0), a.text(1)));
      steps["unowned_items.move_item"] = BattleSteps.plain((p, a) =>
         UnownedItemEdits.move(p, a.text(0), a.text(1), a.place(2)));
      steps["unowned_items.set_roll"] = BattleSteps.plain((p, a) => UnownedItemEdits.set_roll(p, a.some(0), a.text(1)));
   }
}
