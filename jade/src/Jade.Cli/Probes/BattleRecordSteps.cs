using Jade.Core.Battles;
using Jade.Core.Battles.Structure;

namespace Jade.Cli.Probes;

/// <summary>The steps on what creatures are made of: the record, resources, generation, fields and growth.</summary>
internal static class BattleRecordSteps
{
   /// <summary>Adds the steps.</summary>
   public static void add(Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> steps)
   {
      steps["record.set_move_slots"] = BattleSteps.plain((p, a) => Record.set_move_slots(p, a.number(0)));
      steps["record.set_party_size"] = BattleSteps.plain((p, a) => Record.set_party_size(p, a.number(0)));
      steps["record.add_engine_role"] = BattleSteps.plain((p, a) => Record.add_engine_role(p, a.text(0), a.at(1)));
      steps["record.add_custom_role"] = BattleSteps.plain((p, a) =>
         Record.add_custom_role(p, a.text(0), a.number(1), a.some(2), a.some(3), a.at(4)));
      steps["record.remove_role"] = BattleSteps.plain((p, a) => Record.remove(p, a.text(0)));
      steps["record.move_role_to"] = BattleSteps.plain((p, a) => Record.move_to(p, a.text(0), a.place(1)));
      steps["record.move_role"] = BattleSteps.plain((p, a) => Record.move(p, a.text(0), a.place(1)));
      steps["record.rename_role"] = BattleSteps.plain((p, a) => Record.rename(p, a.text(0), a.text(1)));
      steps["record.set_role"] = BattleSteps.plain((p, a) => Record.set(p, a.text(0), a.text(1), a.some(2)));
      steps["record.set_stored"] = BattleSteps.plain((p, a) => Record.set_stored(p, a.text(0), a.flag(1)));
      steps["record.set_transfer_default"] = BattleSteps.plain((p, a) =>
         RecordTransfer.set_default(p, a.text(0), a.some(1), a.word(2)));

      steps["resources.add_resource"] = BattleSteps.plain((p, a) =>
         Resources.add(p, a.text(0), a.text(1), a.word(2), a.word(3), a.word(4), a.at(5)));
      steps["resources.remove_resource"] = BattleSteps.plain((p, a) => Resources.remove(p, a.text(0)));
      steps["resources.move_resource"] = BattleSteps.plain((p, a) => Resources.move(p, a.text(0), a.place(1)));
      steps["resources.rename_resource"] = (p, a) => Resources.rename(p, a.text(0), a.text(1));
      steps["resources.set_scope"] = BattleSteps.plain((p, a) => Resources.set_scope(p, a.text(0), a.text(1)));
      steps["resources.set_resource"] = BattleSteps.plain((p, a) => Resources.set(p, a.text(0), a.text(1), a.value(2)));
      steps["resources.set_cost"] = BattleSteps.plain((p, a) =>
         Resources.set_cost(p, a.text(0), a.text(1), a.value(2)));
      steps["resources.reset_cost"] = BattleSteps.plain((p, a) => Resources.reset_cost(p, a.text(0)));

      steps["species_fields.add_field"] = BattleSteps.plain((p, a) =>
         SpeciesFields.add(p, a.text(0), a.number(1), a.some(2), a.at(3)));
      steps["species_fields.remove_field"] = BattleSteps.plain((p, a) => SpeciesFields.remove(p, a.text(0)));
      steps["species_fields.rename_field"] = (p, a) => SpeciesFields.rename(p, a.text(0), a.text(1));
      steps["species_fields.move_field"] = BattleSteps.plain((p, a) => SpeciesFields.move(p, a.text(0), a.place(1)));
      steps["species_fields.set_width"] = BattleSteps.plain((p, a) =>
         SpeciesFields.set_width(p, a.text(0), a.number(1)));
      steps["species_fields.set_default"] = BattleSteps.plain((p, a) =>
         SpeciesFields.set_default(p, a.text(0), a.value(1)));
      steps["species_fields.set_value"] = BattleSteps.plain((p, a) =>
         SpeciesFields.set_value(p, a.text(0), a.text(1), a.value(2)));
      steps["species_fields.set_values"] = BattleSteps.plain((p, a) =>
         SpeciesFields.set_values(p, a.text(0), a.texts(1)));
      steps["species_fields.rename_value"] = (p, a) => SpeciesFields.rename_value(p, a.text(0), a.text(1), a.text(2));

      steps["progression.set_policy"] = BattleSteps.plain((p, a) => Generation.set_choice(p, a.text(0), a.word(1)));
      steps["progression.add_entry"] = BattleSteps.plain((p, a) => Generation.add(p, a.text(0), a.text(1), a.at(2)));
      steps["progression.remove_entry"] = BattleSteps.plain((p, a) => Generation.remove(p, a.place(0)));
      steps["progression.move_entry_to"] = BattleSteps.plain((p, a) => Generation.move_to(p, a.place(0), a.place(1)));
      steps["progression.set_role"] = BattleSteps.plain((p, a) => Generation.set_role(p, a.place(0), a.text(1)));
      steps["progression.set_way"] = BattleSteps.plain((p, a) => Generation.set_way(p, a.place(0), a.text(1)));
      steps["progression.set_random"] = BattleSteps.plain((p, a) =>
         Generation.set_random(p, a.place(0), a.text(1), a.text(2)));
      steps["progression.set_order"] = BattleSteps.plain((p, a) => Generation.set_order(p, a.place(0), a.word(1)));
      steps["progression.set_constant"] = BattleSteps.plain((p, a) =>
         Generation.set_constant(p, a.place(0), a.number(1)));
      steps["progression.set_derived"] = BattleSteps.plain((p, a) =>
         Generation.set_derived(p, a.place(0), a.text(1), a.list(2)));
      steps["progression.reset_generation"] = BattleSteps.plain((p, a) => Generation.reset(p));

      steps["transformation.set_cancel"] = BattleSteps.plain((p, a) => Transformation.set_cancel(p, a.texts(0)));
      steps["transformation.set_blocked"] = BattleSteps.plain((p, a) => Transformation.set_blocked(p, a.word(0)));
      steps["transformation.set_learn"] = BattleSteps.plain((p, a) => Transformation.set_learn(p, a.choice(0)));
      steps["transformation.set_form_role"] = BattleSteps.plain((p, a) => Transformation.set_form_role(p, a.word(0)));
      steps["transformation.add_context"] = BattleSteps.plain((p, a) =>
         Transformation.add_context(p, a.text(0), a.some_texts(1), a.pair(2), a.value(3)));
      steps["transformation.remove_context"] = BattleSteps.plain((p, a) => Transformation.remove_context(p, a.text(0)));
      steps["transformation.set_context"] = BattleSteps.plain((p, a) =>
         Transformation.set_context(p, a.text(0), a.text(1), a.value(2)));
      steps["transformation.enable_training"] = BattleSteps.plain((p, a) =>
         Transformation.enable_training(p, a.text(0)));
      steps["transformation.disable_training"] = BattleSteps.plain((p, a) => Transformation.disable_training(p));
      steps["transformation.set_training"] = BattleSteps.plain((p, a) =>
         Transformation.set_training(p, a.text(0), a.value(1)));
      steps["transformation.set_yield_field"] = BattleSteps.plain((p, a) =>
         Transformation.set_yield(p, a.text(0), a.word(1)));

      steps["field_effects.add_effect"] = BattleSteps.plain((p, a) =>
         FieldEffects.add(p, a.text(0), a.word(1), a.at(2)));
      steps["field_effects.remove_effect"] = BattleSteps.plain((p, a) => FieldEffects.remove(p, a.text(0)));
      steps["field_effects.rename_effect"] = (p, a) => FieldEffects.rename(p, a.text(0), a.text(1));
      steps["field_effects.move_effect"] = BattleSteps.plain((p, a) =>
         FieldEffects.LIST.move(p, a.text(0), a.place(1)));
      steps["field_effects.set_unit"] = BattleSteps.plain((p, a) => FieldEffects.set_unit(p, a.text(0), a.text(1)));
      steps["field_effects.set_stack"] = BattleSteps.plain((p, a) => FieldEffects.set_stack(p, a.text(0), a.text(1)));
      steps["field_effects.set_expiry"] = BattleSteps.plain((p, a) => FieldEffects.set_expiry(p, a.text(0), a.text(1)));
      steps["field_effects.set_persists"] = BattleSteps.plain((p, a) =>
         FieldEffects.set_persists(p, a.text(0), a.flag(1)));
      steps["field_effects.set_item_field_effect"] = BattleSteps.plain((p, a) =>
         FieldEffects.set_of_item(p, a.text(0), a.text(1), a.number(2)));

      steps["step_effects.add_effect"] = BattleSteps.plain((p, a) =>
         StepEffects.add(p, a.text(0), a.number(1), a.at(2)));
      steps["step_effects.remove_effect"] = BattleSteps.plain((p, a) => StepEffects.remove(p, a.text(0)));
      steps["step_effects.rename_effect"] = (p, a) => StepEffects.rename(p, a.text(0), a.text(1));
      steps["step_effects.move_effect"] = BattleSteps.plain((p, a) => StepEffects.LIST.move(p, a.text(0), a.place(1)));
      steps["step_effects.set_every"] = BattleSteps.plain((p, a) => StepEffects.set_every(p, a.text(0), a.number(1)));
      steps["step_effects.set_damage"] = BattleSteps.plain((p, a) => StepEffects.set_damage(p, a.text(0), a.text(1)));
      steps["step_effects.set_message"] = BattleSteps.plain((p, a) =>
         StepEffects.set_message(p, a.text(0), a.text(1), a.word(2)));
      steps["step_effects.set_script"] = BattleSteps.plain((p, a) => StepEffects.set_script(p, a.text(0), a.word(1)));

      steps["field_actions.add_action"] = BattleSteps.plain((p, a) =>
         FieldActions.add(p, a.text(0), a.text(1), a.text(2), a.word(3), a.at(4)));
      steps["field_actions.remove_action"] = BattleSteps.plain((p, a) => FieldActions.LIST.remove(p, a.text(0)));
      steps["field_actions.rename_action"] = (p, a) => FieldActions.rename(p, a.text(0), a.text(1));
      steps["field_actions.move_action"] = BattleSteps.plain((p, a) =>
         FieldActions.LIST.move(p, a.text(0), a.place(1)));
      steps["field_actions.set_requires"] = BattleSteps.plain((p, a) =>
         FieldActions.set_requires(p, a.text(0), a.text(1)));
      steps["field_actions.set_target"] = BattleSteps.plain((p, a) =>
         FieldActions.set_target(p, a.text(0), a.text(1), a.word(2)));
      steps["field_actions.set_ask"] = BattleSteps.plain((p, a) => FieldActions.set_ask(p, a.text(0), a.flag(1)));
      steps["field_actions.set_prompt"] = BattleSteps.plain((p, a) => FieldActions.set_prompt(p, a.text(0), a.text(1)));
      steps["field_actions.set_script"] = BattleSteps.plain((p, a) => FieldActions.set_script(p, a.text(0), a.text(1)));
   }
}
