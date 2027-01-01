/// @file
/// Edits of battles for comparisons: record steps (see battle_steps.h).
#include "battle_steps.h"

#include "battles/structure/field_actions.h"
#include "battles/structure/field_effects.h"
#include "battles/structure/generation.h"
#include "battles/structure/record.h"
#include "battles/structure/record_transfer.h"
#include "battles/structure/resources.h"
#include "battles/structure/species_fields.h"
#include "battles/structure/step_effects.h"
#include "battles/structure/transformation.h"

namespace jasper::probe
{

using namespace battle_edits;

void add_record_steps(BattleSteps& steps)
{
   steps["record.set_move_slots"] = plain([](BattleProject& p, const Step& a)
   {
      record::set_move_slots(p, a.number(0));
   });
   steps["record.set_party_size"] = plain([](BattleProject& p, const Step& a)
   {
      record::set_party_size(p, a.number(0));
   });
   steps["record.add_engine_role"] = plain([](BattleProject& p, const Step& a)
   {
      record::add_engine_role(p, a.text(0), a.at(1));
   });
   steps["record.add_custom_role"] = plain([](BattleProject& p, const Step& a)
   {
      record::add_custom_role(p, {a.text(0), a.value(1), a.value(2), a.value(3), a.at(4)});
   });
   steps["record.remove_role"] = plain([](BattleProject& p, const Step& a) { record::remove(p, a.text(0)); });
   steps["record.move_role_to"] = plain([](BattleProject& p, const Step& a)
   {
      record::move_to(p, a.text(0), a.place(1));
   });
   steps["record.move_role"] = plain([](BattleProject& p, const Step& a) { record::move(p, a.text(0), a.place(1)); });
   steps["record.rename_role"] = plain([](BattleProject& p, const Step& a)
   {
      record::rename(p, a.text(0), a.text(1));
   });
   steps["record.set_role"] = plain([](BattleProject& p, const Step& a)
   {
      record::set(p, a.text(0), a.text(1), a.value(2));
   });
   steps["record.set_stored"] = plain([](BattleProject& p, const Step& a)
   {
      record::set_stored(p, a.text(0), a.flag(1));
   });
   steps["record.set_transfer_default"] = plain([](BattleProject& p, const Step& a)
   {
      record_transfer::set_default(p, a.text(0), a.value(1), a.word(2));
   });
   steps["resources.add_resource"] = plain([](BattleProject& p, const Step& a)
   {
      resources::add(p, {a.text(0), a.text(1), a.word(2), a.word(3), a.word(4), a.at(5)});
   });
   steps["resources.remove_resource"] = plain([](BattleProject& p, const Step& a)
   {
      resources::remove(p, a.text(0));
   });
   steps["resources.move_resource"] = plain([](BattleProject& p, const Step& a)
   {
      resources::move(p, a.text(0), a.place(1));
   });
   steps["resources.rename_resource"] = telling([](BattleProject& p, const Step& a)
   {
      return resources::rename(p, a.text(0), a.text(1));
   });
   steps["resources.set_scope"] = plain([](BattleProject& p, const Step& a)
   {
      resources::set_scope(p, a.text(0), a.text(1));
   });
   steps["resources.set_resource"] = plain([](BattleProject& p, const Step& a)
   {
      resources::set(p, a.text(0), a.text(1), a.value(2));
   });
   steps["resources.set_cost"] = plain([](BattleProject& p, const Step& a)
   {
      resources::set_cost(p, a.text(0), a.text(1), a.value(2));
   });
   steps["resources.reset_cost"] = plain([](BattleProject& p, const Step& a)
   {
      resources::reset_cost(p, a.text(0));
   });
   steps["species_fields.add_field"] = plain([](BattleProject& p, const Step& a)
   {
      species_fields::add(p, a.text(0), a.number(1), a.some(2), a.at(3));
   });
   steps["species_fields.remove_field"] = plain([](BattleProject& p, const Step& a)
   {
      species_fields::remove(p, a.text(0));
   });
   steps["species_fields.rename_field"] = telling([](BattleProject& p, const Step& a)
   {
      return species_fields::rename(p, a.text(0), a.text(1));
   });
   steps["species_fields.move_field"] = plain([](BattleProject& p, const Step& a)
   {
      species_fields::move(p, a.text(0), a.place(1));
   });
   steps["species_fields.set_width"] = plain([](BattleProject& p, const Step& a)
   {
      species_fields::set_width(p, a.text(0), a.number(1));
   });
   steps["species_fields.set_default"] = plain([](BattleProject& p, const Step& a)
   {
      species_fields::set_default(p, a.text(0), a.value(1));
   });
   steps["species_fields.set_value"] = plain([](BattleProject& p, const Step& a)
   {
      species_fields::set_value(p, a.text(0), a.text(1), a.value(2));
   });
   steps["species_fields.set_values"] = plain([](BattleProject& p, const Step& a)
   {
      species_fields::set_values(p, a.text(0), a.texts(1));
   });
   steps["species_fields.rename_value"] = telling([](BattleProject& p, const Step& a)
   {
      return species_fields::rename_value(p, a.text(0), a.text(1), a.text(2));
   });
   steps["progression.set_policy"] = plain([](BattleProject& p, const Step& a)
   {
      generation::set_choice(p, a.text(0), a.word(1));
   });
   steps["progression.add_entry"] = plain([](BattleProject& p, const Step& a)
   {
      generation::add(p, a.text(0), a.text(1), a.at(2));
   });
   steps["progression.remove_entry"] = plain([](BattleProject& p, const Step& a)
   {
      generation::remove(p, a.place(0));
   });
   steps["progression.move_entry_to"] = plain([](BattleProject& p, const Step& a)
   {
      generation::move_to(p, a.place(0), a.place(1));
   });
   steps["progression.set_role"] = plain([](BattleProject& p, const Step& a)
   {
      generation::set_role(p, a.place(0), a.text(1));
   });
   steps["progression.set_way"] = plain([](BattleProject& p, const Step& a)
   {
      generation::set_way(p, a.place(0), a.text(1));
   });
   steps["progression.set_random"] = plain([](BattleProject& p, const Step& a)
   {
      generation::set_random(p, a.place(0), a.text(1), a.text(2));
   });
   steps["progression.set_order"] = plain([](BattleProject& p, const Step& a)
   {
      generation::set_order(p, a.place(0), a.word(1));
   });
   steps["progression.set_constant"] = plain([](BattleProject& p, const Step& a)
   {
      generation::set_constant(p, a.place(0), a.number(1));
   });
   steps["progression.set_derived"] = plain([](BattleProject& p, const Step& a)
   {
      generation::set_derived(p, a.place(0), a.text(1), a.list(2));
   });
   steps["progression.reset_generation"] = plain([](BattleProject& p, const Step&) { generation::reset(p); });
   steps["transformation.set_cancel"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::set_cancel(p, a.texts(0));
   });
   steps["transformation.set_blocked"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::set_blocked(p, a.filled(0));
   });
   steps["transformation.set_learn"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::set_learn(p, a.choice(0));
   });
   steps["transformation.set_form_role"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::set_form_role(p, a.word(0));
   });
   steps["transformation.add_context"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::add_context(p, {a.text(0), a.listed(1), a.pair(2), a.value(3)});
   });
   steps["transformation.remove_context"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::remove_context(p, a.text(0));
   });
   steps["transformation.set_context"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::set_context(p, a.text(0), a.text(1), a.value(2));
   });
   steps["transformation.enable_training"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::enable_training(p, a.text(0));
   });
   steps["transformation.disable_training"] = plain([](BattleProject& p, const Step&)
   {
      transformation::disable_training(p);
   });
   steps["transformation.set_training"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::set_training(p, a.text(0), a.value(1));
   });
   steps["transformation.set_yield_field"] = plain([](BattleProject& p, const Step& a)
   {
      transformation::set_yield(p, a.text(0), a.word(1));
   });
   steps["field_effects.add_effect"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::add(p, a.text(0), a.word(1), a.at(2));
   });
   steps["field_effects.remove_effect"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::remove(p, a.text(0));
   });
   steps["field_effects.rename_effect"] = telling([](BattleProject& p, const Step& a)
   {
      return field_effects::rename(p, a.text(0), a.text(1));
   });
   steps["field_effects.move_effect"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::list().move(p, a.text(0), a.place(1));
   });
   steps["field_effects.set_unit"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::set_unit(p, a.text(0), a.text(1));
   });
   steps["field_effects.set_stack"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::set_stack(p, a.text(0), a.text(1));
   });
   steps["field_effects.set_expiry"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::set_expiry(p, a.text(0), a.text(1));
   });
   steps["field_effects.set_persists"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::set_persists(p, a.text(0), a.flag(1));
   });
   steps["field_effects.set_item_field_effect"] = plain([](BattleProject& p, const Step& a)
   {
      field_effects::set_of_item(p, a.text(0), a.text(1), a.number(2));
   });
   steps["step_effects.add_effect"] = plain([](BattleProject& p, const Step& a)
   {
      step_effects::add(p, a.text(0), a.number(1), a.at(2));
   });
   steps["step_effects.remove_effect"] = plain([](BattleProject& p, const Step& a)
   {
      step_effects::remove(p, a.text(0));
   });
   steps["step_effects.rename_effect"] = telling([](BattleProject& p, const Step& a)
   {
      return step_effects::rename(p, a.text(0), a.text(1));
   });
   steps["step_effects.move_effect"] = plain([](BattleProject& p, const Step& a)
   {
      step_effects::list().move(p, a.text(0), a.place(1));
   });
   steps["step_effects.set_every"] = plain([](BattleProject& p, const Step& a)
   {
      step_effects::set_every(p, a.text(0), a.number(1));
   });
   steps["step_effects.set_damage"] = plain([](BattleProject& p, const Step& a)
   {
      step_effects::set_damage(p, a.text(0), a.text(1));
   });
   steps["step_effects.set_message"] = plain([](BattleProject& p, const Step& a)
   {
      step_effects::set_message(p, a.text(0), a.text(1), a.word(2));
   });
   steps["step_effects.set_script"] = plain([](BattleProject& p, const Step& a)
   {
      step_effects::set_script(p, a.text(0), a.word(1));
   });
   steps["field_actions.add_action"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::add(p, a.text(0), a.text(1), a.text(2), a.word(3), a.at(4));
   });
   steps["field_actions.remove_action"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::list().remove(p, a.text(0));
   });
   steps["field_actions.rename_action"] = telling([](BattleProject& p, const Step& a)
   {
      return field_actions::rename(p, a.text(0), a.text(1));
   });
   steps["field_actions.move_action"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::list().move(p, a.text(0), a.place(1));
   });
   steps["field_actions.set_requires"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::set_requires(p, a.text(0), a.text(1));
   });
   steps["field_actions.set_target"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::set_target(p, a.text(0), a.text(1), a.word(2));
   });
   steps["field_actions.set_ask"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::set_ask(p, a.text(0), a.flag(1));
   });
   steps["field_actions.set_prompt"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::set_prompt(p, a.text(0), a.text(1));
   });
   steps["field_actions.set_script"] = plain([](BattleProject& p, const Step& a)
   {
      field_actions::set_script(p, a.text(0), a.text(1));
   });
}

} // namespace jasper::probe
