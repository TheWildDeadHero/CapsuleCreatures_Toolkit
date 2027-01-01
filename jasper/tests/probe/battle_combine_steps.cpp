/// @file
/// Edits of battles for comparisons: combine steps (see battle_steps.h).
#include "battle_steps.h"

#include "battles/structure/calls.h"
#include "battles/structure/combination.h"
#include "battles/structure/combine_passes.h"
#include "battles/structure/combine_rules.h"
#include "battles/structure/nurseries.h"

namespace jasper::probe
{

using namespace battle_edits;

void add_combine_steps(BattleSteps& steps)
{
   steps["combination.add_method"] = plain([](BattleProject& p, const Step& a)
   {
      combination::add(p, a.text(0), a.place(1), a.at(2));
   });
   steps["combination.remove_method"] = plain([](BattleProject& p, const Step& a)
   {
      combination::remove(p, a.text(0));
   });
   steps["combination.rename_method"] = telling([](BattleProject& p, const Step& a)
   {
      return combination::rename(p, a.text(0), a.text(1));
   });
   steps["combination.move_method"] = plain([](BattleProject& p, const Step& a)
   {
      combination::list().move(p, a.text(0), a.place(1));
   });
   steps["combination.set_label"] = plain([](BattleProject& p, const Step& a)
   {
      combination::list().set_label(p, a.text(0), a.text(1), combination::kLongestLabel);
   });
   steps["combination.set_kind"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_kind(p, a.text(0), a.text(1));
   });
   steps["combination.set_delivery"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_delivery(p, a.text(0), a.text(1));
   });
   steps["combination.set_afterwards"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_afterwards(p, a.text(0), a.text(1));
   });
   steps["combination.set_held_items"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_held_items(p, a.text(0), a.text(1));
   });
   steps["combination.set_result_chooser"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_result_chooser(p, a.text(0), a.text(1));
   });
   steps["combination.set_allow_eggs"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_flag(p, a.text(0), combination::kEggs, a.flag(1));
   });
   steps["combination.set_from_boxes"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_flag(p, a.text(0), "from_boxes", a.flag(1));
   });
   steps["combination.set_level"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_level(p, a.text(0), a.text(1));
   });
   steps["combination.set_value"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_value(p, a.text(0), a.text(1), a.filled(2));
   });
   steps["combination.set_count"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_count(p, a.text(0), a.number(1), a.number(2));
   });
   steps["combination.set_slot_item"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_slot_item(p, a.text(0), a.place(1), a.filled(2));
   });
   steps["combination.set_slot_quantity"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_slot_quantity(p, a.text(0), a.place(1), a.filled(2));
   });
   steps["combination.set_slot_afterwards"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_slot_afterwards(p, a.text(0), a.place(1), a.word(2));
   });
   steps["combination.set_slot_requires"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_slot_requires(p, a.text(0), a.place(1), a.filled(2));
   });
   steps["combination.rename_slot"] = telling([](BattleProject& p, const Step& a)
   {
      return combination::rename_slot(p, a.text(0), a.place(1), a.text(2));
   });
   steps["combination.set_message"] = plain([](BattleProject& p, const Step& a)
   {
      combination::set_message(p, a.text(0), a.text(1), a.word(2));
   });
   steps["combination.add_table"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::add_table(p, a.text(0), a.text(1), a.text(2));
   });
   steps["combination.remove_table"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::remove_table(p, a.text(0), a.text(1));
   });
   steps["combination.rename_table"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::rename_table(p, a.text(0), a.text(1), a.text(2));
   });
   steps["combination.set_table"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::set_table(p, a.text(0), a.text(1), {a.word(2), a.choice(3), a.pair(4)});
   });
   steps["combination.set_cell"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::set_cell(p, a.text(0), a.text(1), {a.value(2), a.value(3), a.value(4)});
   });
   steps["combination.add_rule"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::add(p, a.text(0), *a.value(1).object(), a.at(2));
   });
   steps["combination.remove_rule"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::remove(p, a.text(0), a.place(1));
   });
   steps["combination.move_rule"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::move(p, a.text(0), a.place(1), a.place(2));
   });
   steps["combination.set_rule"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::set(p, a.text(0), a.place(1), {{a.text(2), a.value(3)}});
   });
   steps["combination.set_chance"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::set_chance(p, a.text(0), a.place(1), a.filled(2), a.some(3));
   });
   steps["combination.set_weight"] = plain([](BattleProject& p, const Step& a)
   {
      combine_rules::set_weight(p, a.text(0), a.place(1), a.filled(2));
   });
   steps["combination.set_moves"] = plain([](BattleProject& p, const Step& a)
   {
      combine_passes::set_moves(p, a.text(0), {a.some(1), a.word(2), a.choice(3), a.choice(4)});
   });
   steps["combination.set_source"] = plain([](BattleProject& p, const Step& a)
   {
      combine_passes::set_source(p, a.text(0), {a.text(1), a.flag(2), a.number(3), a.flag(4), a.word(5)});
   });
   steps["combination.remove_source"] = plain([](BattleProject& p, const Step& a)
   {
      combine_passes::remove_source(p, a.text(0), a.text(1));
   });
   steps["combination.add_list"] = plain([](BattleProject& p, const Step& a)
   {
      combine_passes::add_list(p, a.text(0), a.text(1), a.at(2));
   });
   steps["combination.remove_list"] = plain([](BattleProject& p, const Step& a)
   {
      combine_passes::remove_list(p, a.text(0), a.text(1));
   });
   steps["combination.move_list"] = plain([](BattleProject& p, const Step& a)
   {
      combine_passes::move_list(p, a.text(0), a.text(1), a.place(2));
   });
   steps["combination.set_list"] = plain([](BattleProject& p, const Step& a)
   {
      combine_passes::set_list(p, a.text(0), a.text(1), a.text(2), a.value(3));
   });
   steps["nursery.set_refusal"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::set_refusal(p, a.text(0), a.text(1), a.flag(2));
   });
   steps["nursery.set_transfer_eggs"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::set_transfer_eggs(p, a.text(0));
   });
   steps["nursery.enable_eggs"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::enable_eggs(p, {a.text(0), a.text(1), a.text(2), a.text(3)});
   });
   steps["nursery.disable_eggs"] = plain([](BattleProject& p, const Step&) { nurseries::disable_eggs(p); });
   steps["nursery.set_egg"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::set_egg(p, a.text(0), a.word(1));
   });
   steps["nursery.enable_nursery"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::enable(p, {a.text(0), a.text(1)});
   });
   steps["nursery.disable_nursery"] = plain([](BattleProject& p, const Step&) { nurseries::disable(p); });
   steps["nursery.add_nursery"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::add(p, a.text(0), {a.text(1), a.text(2)});
   });
   steps["nursery.remove_nursery"] = plain([](BattleProject& p, const Step& a) { nurseries::remove(p, a.text(0)); });
   steps["nursery.rename_nursery"] = telling([](BattleProject& p, const Step& a)
   {
      return nurseries::rename(p, a.text(0), a.text(1));
   });
   steps["nursery.move_nursery"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::move(p, a.text(0), a.place(1));
   });
   steps["nursery.set_nursery"] = plain([](BattleProject& p, const Step& a)
   {
      nurseries::set(p, a.text(0), a.value(1), a.word(2));
   });
   steps["calls.add_list"] = plain([](BattleProject& p, const Step& a)
   {
      calls::add_list(p, a.text(0), a.number(1));
   });
   steps["calls.add_method"] = plain([](BattleProject& p, const Step& a)
   {
      calls::add_method(p, a.text(0), a.word(1));
   });
   steps["calls.remove"] = plain([](BattleProject& p, const Step& a) { calls::remove(p, a.text(0), a.text(1)); });
   steps["calls.rename"] = telling([](BattleProject& p, const Step& a)
   {
      return calls::rename(p, a.text(0), a.text(1), a.text(2));
   });
   steps["calls.move"] = plain([](BattleProject& p, const Step& a)
   {
      calls::move(p, a.text(0), a.text(1), a.place(2));
   });
   steps["calls.set_list"] = plain([](BattleProject& p, const Step& a)
   {
      calls::set_list(p, a.text(0), a.text(1), a.value(2));
   });
   steps["calls.set_method"] = plain([](BattleProject& p, const Step& a)
   {
      calls::set_method(p, a.text(0), a.text(1), a.value(2));
   });
   steps["calls.add_change"] = plain([](BattleProject& p, const Step& a)
   {
      calls::add_change(p, a.text(0), a.text(1), a.text(2), a.text(3));
   });
   steps["calls.set_change"] = plain([](BattleProject& p, const Step& a)
   {
      calls::set_change(p, a.text(0), a.place(1), a.text(2));
   });
   steps["calls.remove_change"] = plain([](BattleProject& p, const Step& a)
   {
      calls::remove_change(p, a.text(0), a.place(1));
   });
   steps["calls.set_script"] = plain([](BattleProject& p, const Step& a)
   {
      calls::set_script(p, a.text(0), a.word(1));
   });
}

} // namespace jasper::probe
