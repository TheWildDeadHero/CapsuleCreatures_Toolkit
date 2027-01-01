using Jade.Core.Battles;
using Jade.Core.Battles.Structure;

namespace Jade.Cli.Probes;

/// <summary>Editing steps on passive slots, pockets, boxes and delayed hits.</summary>
internal static class BattlePlaceSteps
{
   /// <summary>Adds the steps by their names.</summary>
   public static void add(Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> steps)
   {
      steps["passive_slots.add_slot"] = BattleSteps.plain((p, a) =>
         PassiveSlots.add(p, a.text(0), a.flag(1), a.at(2)));
      steps["passive_slots.remove_slot"] = (p, a) => PassiveSlots.remove(p, a.text(0));
      steps["passive_slots.rename_slot"] = BattleSteps.plain((p, a) => PassiveSlots.rename(p, a.text(0), a.text(1)));
      steps["passive_slots.move_slot"] = BattleSteps.plain((p, a) => PassiveSlots.move(p, a.text(0), a.place(1)));
      steps["passive_slots.set_rolled"] = BattleSteps.plain((p, a) =>
         PassiveSlots.set_rolled(p, a.text(0), a.flag(1)));

      steps["pockets.add_pocket"] = BattleSteps.plain((p, a) =>
         Pockets.add(p, a.text(0), a.word(1), a.number(2), a.at(3)));
      steps["pockets.remove_pocket"] = BattleSteps.plain((p, a) => Pockets.remove(p, a.text(0)));
      steps["pockets.rename_pocket"] = BattleSteps.plain((p, a) => Pockets.rename(p, a.text(0), a.text(1)));
      steps["pockets.move_pocket"] = BattleSteps.plain((p, a) => Pockets.move(p, a.text(0), a.place(1)));
      steps["pockets.set_label"] = BattleSteps.plain((p, a) =>
         Pockets.set(p, a.text(0), Pockets.LABEL, a.text(1)));
      steps["pockets.set_sort"] = BattleSteps.plain((p, a) => Pockets.set(p, a.text(0), Pockets.SORT, a.text(1)));
      steps["pockets.set_number"] = BattleSteps.plain((p, a) => Pockets.set(p, a.text(0), a.text(1), a.number(2)));
      steps["pockets.move_items"] = BattleSteps.plain((p, a) => Pockets.move_items(p, a.text(0), a.word(1)));

      steps["storage.enable"] = BattleSteps.plain((p, a) => Storage.enable(p, a.number(0), a.number(1)));
      steps["storage.disable"] = BattleSteps.plain((p, _) => Storage.disable(p));
      steps["storage.set_field"] = BattleSteps.plain((p, a) => Storage.set(p, a.text(0), a.number(1)));
      steps["storage.set_names"] = BattleSteps.plain((p, a) => Storage.set_pattern(p, a.text(0)));
      steps["storage.rename_box"] = BattleSteps.plain((p, a) => Storage.rename(p, a.place(0), a.text(1)));

      steps["delayed_hits.add_hit"] = BattleSteps.plain((p, a) => DelayedHitEdits.add(p, a.text(0), a.at(1)));
      steps["delayed_hits.remove_hit"] = BattleSteps.plain((p, a) => DelayedHitEdits.remove(p, a.text(0)));
      steps["delayed_hits.rename_hit"] = (p, a) => DelayedHitEdits.rename(p, a.text(0), a.text(1));
      steps["delayed_hits.move_hit"] = BattleSteps.plain((p, a) =>
         DelayedHitEdits.LIST.move(p, a.text(0), a.place(1)));
      steps["delayed_hits.set_at_use"] = BattleSteps.plain((p, a) =>
         DelayedHitEdits.set_at_use(p, a.text(0), a.texts(1)));
      steps["delayed_hits.set_flag"] = BattleSteps.plain((p, a) =>
         DelayedHitEdits.set_flag(p, a.text(0), a.text(1), a.flag(2)));
      steps["delayed_hits.set_accuracy"] = BattleSteps.plain((p, a) =>
         DelayedHitEdits.set_accuracy(p, a.text(0), a.number(1)));
      steps["delayed_hits.set_miss_message"] = BattleSteps.plain((p, a) =>
         DelayedHitEdits.set_miss_message(p, a.text(0), a.text(1)));
   }
}
