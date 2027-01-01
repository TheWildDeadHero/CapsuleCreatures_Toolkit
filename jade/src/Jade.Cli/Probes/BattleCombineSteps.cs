using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The steps on combining creatures and items, nurseries, eggs and calls.</summary>
internal static class BattleCombineSteps
{
   /// <summary>Adds the steps.</summary>
   public static void add(Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> steps)
   {
      steps["combination.add_method"] = BattleSteps.plain((p, a) => Combination.add(p, a.text(0), a.place(1), a.at(2)));
      steps["combination.remove_method"] = BattleSteps.plain((p, a) => Combination.remove(p, a.text(0)));
      steps["combination.rename_method"] = (p, a) => Combination.rename(p, a.text(0), a.text(1));
      steps["combination.move_method"] = BattleSteps.plain((p, a) => Combination.LIST.move(p, a.text(0), a.place(1)));
      steps["combination.set_label"] = BattleSteps.plain((p, a) =>
         Combination.LIST.set_label(p, a.text(0), a.text(1), Combination.LONGEST_LABEL));
      steps["combination.set_kind"] = BattleSteps.plain((p, a) => Combination.set_kind(p, a.text(0), a.text(1)));
      steps["combination.set_delivery"] = BattleSteps.plain((p, a) =>
         Combination.set_delivery(p, a.text(0), a.text(1)));
      steps["combination.set_afterwards"] = BattleSteps.plain((p, a) =>
         Combination.set_afterwards(p, a.text(0), a.text(1)));
      steps["combination.set_held_items"] = BattleSteps.plain((p, a) =>
         Combination.set_held_items(p, a.text(0), a.text(1)));
      steps["combination.set_result_chooser"] = BattleSteps.plain((p, a) =>
         Combination.set_result_chooser(p, a.text(0), a.text(1)));
      steps["combination.set_allow_eggs"] = BattleSteps.plain((p, a) =>
         Combination.set_flag(p, a.text(0), Combination.EGGS, a.flag(1)));
      steps["combination.set_from_boxes"] = BattleSteps.plain((p, a) =>
         Combination.set_flag(p, a.text(0), "from_boxes", a.flag(1)));
      steps["combination.set_level"] = BattleSteps.plain((p, a) => Combination.set_level(p, a.text(0), a.text(1)));
      steps["combination.set_value"] = BattleSteps.plain((p, a) =>
         Combination.set_value(p, a.text(0), a.text(1), a.word(2)));
      steps["combination.set_count"] = BattleSteps.plain((p, a) =>
         Combination.set_count(p, a.text(0), a.number(1), a.number(2)));
      steps["combination.set_slot_item"] = BattleSteps.plain((p, a) =>
         Combination.set_slot_item(p, a.text(0), a.place(1), a.word(2)));
      steps["combination.set_slot_quantity"] = BattleSteps.plain((p, a) =>
         Combination.set_slot_quantity(p, a.text(0), a.place(1), a.word(2)));
      steps["combination.set_slot_afterwards"] = BattleSteps.plain((p, a) =>
         Combination.set_slot_afterwards(p, a.text(0), a.place(1), a.word(2)));
      steps["combination.set_slot_requires"] = BattleSteps.plain((p, a) =>
         Combination.set_slot_requires(p, a.text(0), a.place(1), a.word(2)));
      steps["combination.rename_slot"] = (p, a) => Combination.rename_slot(p, a.text(0), a.place(1), a.text(2));
      steps["combination.set_message"] = BattleSteps.plain((p, a) =>
         Combination.set_message(p, a.text(0), a.text(1), a.word(2)));
      steps["combination.add_table"] = BattleSteps.plain((p, a) =>
         CombineRules.add_table(p, a.text(0), a.text(1), a.text(2)));
      steps["combination.remove_table"] = BattleSteps.plain((p, a) =>
         CombineRules.remove_table(p, a.text(0), a.text(1)));
      steps["combination.rename_table"] = BattleSteps.plain((p, a) =>
         CombineRules.rename_table(p, a.text(0), a.text(1), a.text(2)));
      steps["combination.set_table"] = BattleSteps.plain((p, a) =>
         CombineRules.set_table(p, a.text(0), a.text(1), a.word(2), a.choice(3), a.pair(4)));
      steps["combination.set_cell"] = BattleSteps.plain((p, a) =>
         CombineRules.set_cell(p, a.text(0), a.text(1), a.value(2), a.value(3), a.value(4)));
      steps["combination.add_rule"] = BattleSteps.plain((p, a) =>
         CombineRules.add(p, a.text(0), (JsonObject)a.value(1)!, a.at(2)));
      steps["combination.remove_rule"] = BattleSteps.plain((p, a) => CombineRules.remove(p, a.text(0), a.place(1)));
      steps["combination.move_rule"] = BattleSteps.plain((p, a) =>
         CombineRules.move(p, a.text(0), a.place(1), a.place(2)));
      steps["combination.set_rule"] = BattleSteps.plain((p, a) =>
         CombineRules.set(p, a.text(0), a.place(1), a.text(2), a.value(3)));
      steps["combination.set_chance"] = BattleSteps.plain((p, a) =>
         CombineRules.set_chance(p, a.text(0), a.place(1), a.word(2), a.some(3)));
      steps["combination.set_weight"] = BattleSteps.plain((p, a) =>
         CombineRules.set_weight(p, a.text(0), a.place(1), a.word(2)));
      steps["combination.set_moves"] = BattleSteps.plain((p, a) =>
         CombinePasses.set_moves(p, a.text(0), a.some(1), a.word(2), a.choice(3), a.choice(4)));
      steps["combination.set_source"] = BattleSteps.plain((p, a) =>
         CombinePasses.set_source(p, a.text(0), a.text(1), a.flag(2), a.number(3), a.flag(4), a.word(5)));
      steps["combination.remove_source"] = BattleSteps.plain((p, a) =>
         CombinePasses.remove_source(p, a.text(0), a.text(1)));
      steps["combination.add_list"] = BattleSteps.plain((p, a) =>
         CombinePasses.add_list(p, a.text(0), a.text(1), a.at(2)));
      steps["combination.remove_list"] = BattleSteps.plain((p, a) =>
         CombinePasses.remove_list(p, a.text(0), a.text(1)));
      steps["combination.move_list"] = BattleSteps.plain((p, a) =>
         CombinePasses.move_list(p, a.text(0), a.text(1), a.place(2)));
      steps["combination.set_list"] = BattleSteps.plain((p, a) =>
         CombinePasses.set_list(p, a.text(0), a.text(1), a.text(2), a.value(3)));

      steps["nursery.set_refusal"] = BattleSteps.plain((p, a) =>
         Nurseries.set_refusal(p, a.text(0), a.text(1), a.flag(2)));
      steps["nursery.set_transfer_eggs"] = BattleSteps.plain((p, a) => Nurseries.set_transfer_eggs(p, a.text(0)));
      steps["nursery.enable_eggs"] = BattleSteps.plain((p, a) =>
         Nurseries.enable_eggs(p, a.text(0), a.text(1), a.text(2), a.text(3)));
      steps["nursery.disable_eggs"] = BattleSteps.plain((p, a) => Nurseries.disable_eggs(p));
      steps["nursery.set_egg"] = BattleSteps.plain((p, a) => Nurseries.set_egg(p, a.text(0), a.word(1)));
      steps["nursery.enable_nursery"] = BattleSteps.plain((p, a) => Nurseries.enable(p, a.text(0), a.text(1)));
      steps["nursery.disable_nursery"] = BattleSteps.plain((p, a) => Nurseries.disable(p));
      steps["nursery.add_nursery"] = BattleSteps.plain((p, a) => Nurseries.add(p, a.text(0), a.text(1), a.text(2)));
      steps["nursery.remove_nursery"] = BattleSteps.plain((p, a) => Nurseries.remove(p, a.text(0)));
      steps["nursery.rename_nursery"] = (p, a) => Nurseries.rename(p, a.text(0), a.text(1));
      steps["nursery.move_nursery"] = BattleSteps.plain((p, a) => Nurseries.move(p, a.text(0), a.place(1)));
      steps["nursery.set_nursery"] = BattleSteps.plain((p, a) => Nurseries.set(p, a.text(0), a.value(1), a.word(2)));

      steps["calls.add_list"] = BattleSteps.plain((p, a) => Calls.add_list(p, a.text(0), a.number(1)));
      steps["calls.add_method"] = BattleSteps.plain((p, a) => Calls.add_method(p, a.text(0), a.word(1)));
      steps["calls.remove"] = BattleSteps.plain((p, a) => Calls.remove(p, a.text(0), a.text(1)));
      steps["calls.rename"] = (p, a) => Calls.rename(p, a.text(0), a.text(1), a.text(2));
      steps["calls.move"] = BattleSteps.plain((p, a) => Calls.move(p, a.text(0), a.text(1), a.place(2)));
      steps["calls.set_list"] = BattleSteps.plain((p, a) => Calls.set_list(p, a.text(0), a.text(1), a.value(2)));
      steps["calls.set_method"] = BattleSteps.plain((p, a) => Calls.set_method(p, a.text(0), a.text(1), a.value(2)));
      steps["calls.add_change"] = BattleSteps.plain((p, a) =>
         Calls.add_change(p, a.text(0), a.text(1), a.text(2), a.text(3)));
      steps["calls.set_change"] = BattleSteps.plain((p, a) => Calls.set_change(p, a.text(0), a.place(1), a.text(2)));
      steps["calls.remove_change"] = BattleSteps.plain((p, a) => Calls.remove_change(p, a.text(0), a.place(1)));
      steps["calls.set_script"] = BattleSteps.plain((p, a) => Calls.set_script(p, a.text(0), a.word(1)));
   }
}
