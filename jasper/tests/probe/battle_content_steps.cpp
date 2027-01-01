/// @file
/// Edits of battles for comparisons: content steps (see battle_steps.h).
#include "battle_steps.h"

#include "battles/battle_entries.h"
#include "battles/content/ai_edits.h"
#include "battles/content/growth_edits.h"
#include "battles/content/inventory.h"
#include "battles/content/old_ai_flags.h"
#include "battles/content/point_handlers.h"
#include "battles/content/unowned_item_edits.h"
#include "battles/old_forms.h"

namespace jasper::probe
{

using namespace battle_edits;

void add_content_steps(BattleSteps& steps)
{
   steps["battle.migrate_forms"] = telling([](BattleProject& p, const Step&) { return old_forms::migrate(p); });
   steps["battle.migrate_flags"] = telling([](BattleProject& p, const Step&) { return old_ai_flags::migrate(p); });
   steps["battle.move_base_fields"] = telling([](BattleProject& p, const Step&)
   {
      return battle_entries::move_base_fields(p);
   });
   steps["battle.add_entry"] = telling([](BattleProject& p, const Step& a)
   {
      return battle_entries::add(p, a.text(0), {a.text(1), a.word(2), a.flag(3)});
   });
   steps["battle.rename_entry"] = telling([](BattleProject& p, const Step& a)
   {
      return battle_entries::rename(p, a.text(0), a.text(1), a.text(2));
   });
   steps["battle.remove_entry"] = plain([](BattleProject& p, const Step& a)
   {
      battle_entries::remove(p, a.text(0), a.text(1));
   });
   steps["battle.move_entry"] = telling([](BattleProject& p, const Step& a)
   {
      return battle_entries::move(p, a.text(0), a.text(1), a.place(2));
   });
   steps["battle.set_field"] = plain([](BattleProject& p, const Step& a)
   {
      battle_entries::set(p, a.text(0), a.text(1), a.text(2), a.value(3));
   });
   steps["species_growth.add_transform"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::add_transform(p, a.text(0), {a.text(1), a.text(2), a.listed(3), a.flag(4), a.word(5)});
   });
   steps["species_growth.remove_transform"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::remove_transform(p, a.text(0), a.place(1));
   });
   steps["species_growth.move_transform"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::move_transform(p, a.text(0), a.place(1), a.place(2));
   });
   steps["species_growth.set_transform"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::set_transform(p, a.text(0), a.place(1), a.text(2), a.value(3));
   });
   steps["species_growth.add_form"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::add_form(p, a.text(0), {a.text(1), a.filled(2), a.listed(3)});
   });
   steps["species_growth.remove_form"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::remove_form(p, a.text(0), a.text(1));
   });
   steps["species_growth.rename_form"] = telling([](BattleProject& p, const Step& a)
   {
      return growth_edits::rename_form(p, a.text(0), a.text(1), a.text(2));
   });
   steps["species_growth.set_form"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::set_form(p, a.text(0), a.text(1), a.text(2), a.value(3));
   });
   steps["species_growth.set_yield"] = plain([](BattleProject& p, const Step& a)
   {
      growth_edits::set_yield(p, a.text(0), a.text(1), a.some(2));
   });
   steps["ai.add_profile"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::add(p, a.text(0), a.word(1), a.at(2));
   });
   steps["ai.remove_profile"] = plain([](BattleProject& p, const Step& a) { ai_edits::remove(p, a.text(0)); });
   steps["ai.rename_profile"] = telling([](BattleProject& p, const Step& a)
   {
      return ai_edits::rename(p, a.text(0), a.text(1));
   });
   steps["ai.move_profile"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::move(p, a.text(0), a.place(1));
   });
   steps["ai.set_default"] = plain([](BattleProject& p, const Step& a) { ai_edits::set_default(p, a.text(0)); });
   steps["ai.set_party_profile"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::set_of_party(p, a.text(0), a.word(1));
   });
   steps["ai.add_rule"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::add_rule(p, a.text(0), a.text(1), a.text(2), a.word(3), a.at(4));
   });
   steps["ai.remove_rule"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::remove_rule(p, {a.text(0), a.text(1), a.place(2)});
   });
   steps["ai.move_rule"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::move_rule(p, {a.text(0), a.text(1), a.place(2)}, a.place(3));
   });
   steps["ai.set_rule_arg"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::set_number(p, {a.text(0), a.text(1), a.place(2)}, a.text(3), a.some(4));
   });
   steps["ai.set_rule_item"] = plain([](BattleProject& p, const Step& a)
   {
      ai_edits::set_item(p, a.text(0), a.place(1), a.text(2));
   });
   steps["holders.set_announce"] = plain([](BattleProject& p, const Step& a)
   {
      point_handlers::set_announced(p, {a.text(0), a.text(1)}, a.flag(2));
   });
   steps["holders.add_handler"] = plain([](BattleProject& p, const Step& a)
   {
      point_handlers::add(p, {a.text(0), a.text(1)}, {a.text(2), a.text(3)}, a.at(4));
   });
   steps["holders.set_handler"] = plain([](BattleProject& p, const Step& a)
   {
      point_handlers::set(p, {a.text(0), a.text(1)}, a.place(2), a.word(3), a.word(4));
   });
   steps["holders.remove_handler"] = plain([](BattleProject& p, const Step& a)
   {
      point_handlers::remove(p, {a.text(0), a.text(1)}, a.place(2));
   });
   steps["holders.move_handler"] = plain([](BattleProject& p, const Step& a)
   {
      point_handlers::move(p, {a.text(0), a.text(1)}, a.place(2), a.place(3));
   });
   steps["inventory.set_item_field"] = plain([](BattleProject& p, const Step& a)
   {
      inventory::set(p, a.text(0), a.text(1), a.value(2));
   });
   steps["inventory.add_use_handler"] = plain([](BattleProject& p, const Step& a)
   {
      inventory::add_use(p, a.text(0), a.text(1));
   });
   steps["inventory.add_shop"] = plain([](BattleProject& p, const Step& a) { inventory::add_shop(p, a.text(0)); });
   steps["inventory.remove_shop"] = plain([](BattleProject& p, const Step& a)
   {
      inventory::remove_shop(p, a.text(0));
   });
   steps["inventory.rename_shop"] = plain([](BattleProject& p, const Step& a)
   {
      inventory::rename_shop(p, a.text(0), a.text(1));
   });
   steps["inventory.add_shop_item"] = plain([](BattleProject& p, const Step& a)
   {
      inventory::add_shop_item(p, a.text(0), a.text(1), a.at(2));
   });
   steps["inventory.remove_shop_item"] = plain([](BattleProject& p, const Step& a)
   {
      inventory::remove_shop_item(p, a.text(0), a.text(1));
   });
   steps["unowned_items.set_item"] = plain([](BattleProject& p, const Step& a)
   {
      unowned_item_edits::set(p, a.text(0), a.text(1), a.value(2));
   });
   steps["unowned_items.remove_item"] = plain([](BattleProject& p, const Step& a)
   {
      unowned_item_edits::remove(p, a.text(0), a.text(1));
   });
   steps["unowned_items.move_item"] = plain([](BattleProject& p, const Step& a)
   {
      unowned_item_edits::move(p, a.text(0), a.text(1), a.place(2));
   });
   steps["unowned_items.set_roll"] = plain([](BattleProject& p, const Step& a)
   {
      unowned_item_edits::set_roll(p, a.some(0), a.text(1));
   });
}

} // namespace jasper::probe
