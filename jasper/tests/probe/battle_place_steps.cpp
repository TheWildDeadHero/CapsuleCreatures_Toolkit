/// @file
/// Edits of battles for comparisons: place steps (see battle_steps.h).
#include "battle_steps.h"

#include "battles/structure/delayed_hit_edits.h"
#include "battles/structure/passive_slots.h"
#include "battles/structure/pockets.h"
#include "battles/structure/storage.h"

namespace jasper::probe
{

using namespace battle_edits;

void add_place_steps(BattleSteps& steps)
{
   steps["passive_slots.add_slot"] = plain([](BattleProject& p, const Step& a)
   {
      passive_slots::add(p, a.text(0), a.flag(1), a.at(2));
   });
   steps["passive_slots.remove_slot"] = telling([](BattleProject& p, const Step& a)
   {
      return passive_slots::remove(p, a.text(0));
   });
   steps["passive_slots.rename_slot"] = plain([](BattleProject& p, const Step& a)
   {
      passive_slots::rename(p, a.text(0), a.text(1));
   });
   steps["passive_slots.move_slot"] = plain([](BattleProject& p, const Step& a)
   {
      passive_slots::move(p, a.text(0), a.place(1));
   });
   steps["passive_slots.set_rolled"] = plain([](BattleProject& p, const Step& a)
   {
      passive_slots::set_rolled(p, a.text(0), a.flag(1));
   });
   steps["pockets.add_pocket"] = plain([](BattleProject& p, const Step& a)
   {
      pockets::add(p, a.text(0), a.word(1), a.number(2), a.at(3));
   });
   steps["pockets.remove_pocket"] = plain([](BattleProject& p, const Step& a) { pockets::remove(p, a.text(0)); });
   steps["pockets.rename_pocket"] = plain([](BattleProject& p, const Step& a)
   {
      pockets::rename(p, a.text(0), a.text(1));
   });
   steps["pockets.move_pocket"] = plain([](BattleProject& p, const Step& a)
   {
      pockets::move(p, a.text(0), a.place(1));
   });
   steps["pockets.set_label"] = plain([](BattleProject& p, const Step& a)
   {
      pockets::set(p, a.text(0), kLabel, a.text(1));
   });
   steps["pockets.set_sort"] = plain([](BattleProject& p, const Step& a)
   {
      pockets::set(p, a.text(0), pockets::kSort, a.text(1));
   });
   steps["pockets.set_number"] = plain([](BattleProject& p, const Step& a)
   {
      pockets::set(p, a.text(0), a.text(1), a.number(2));
   });
   steps["pockets.move_items"] = plain([](BattleProject& p, const Step& a)
   {
      pockets::move_items(p, a.text(0), a.word(1));
   });
   steps["storage.enable"] = plain([](BattleProject& p, const Step& a)
   {
      storage::enable(p, a.number(0), a.number(1));
   });
   steps["storage.disable"] = plain([](BattleProject& p, const Step&) { storage::disable(p); });
   steps["storage.set_field"] = plain([](BattleProject& p, const Step& a)
   {
      storage::set(p, a.text(0), a.number(1));
   });
   steps["storage.set_names"] = plain([](BattleProject& p, const Step& a) { storage::set_pattern(p, a.text(0)); });
   steps["storage.rename_box"] = plain([](BattleProject& p, const Step& a)
   {
      storage::rename(p, a.place(0), a.text(1));
   });
   steps["delayed_hits.add_hit"] = plain([](BattleProject& p, const Step& a)
   {
      delayed_hit_edits::add(p, a.text(0), a.at(1));
   });
   steps["delayed_hits.remove_hit"] = plain([](BattleProject& p, const Step& a)
   {
      delayed_hit_edits::remove(p, a.text(0));
   });
   steps["delayed_hits.rename_hit"] = telling([](BattleProject& p, const Step& a)
   {
      return delayed_hit_edits::rename(p, a.text(0), a.text(1));
   });
   steps["delayed_hits.move_hit"] = plain([](BattleProject& p, const Step& a)
   {
      delayed_hit_edits::list().move(p, a.text(0), a.place(1));
   });
   steps["delayed_hits.set_at_use"] = plain([](BattleProject& p, const Step& a)
   {
      delayed_hit_edits::set_at_use(p, a.text(0), a.texts(1));
   });
   steps["delayed_hits.set_flag"] = plain([](BattleProject& p, const Step& a)
   {
      delayed_hit_edits::set_flag(p, a.text(0), a.text(1), a.flag(2));
   });
   steps["delayed_hits.set_accuracy"] = plain([](BattleProject& p, const Step& a)
   {
      delayed_hit_edits::set_accuracy(p, a.text(0), a.number(1));
   });
   steps["delayed_hits.set_miss_message"] = plain([](BattleProject& p, const Step& a)
   {
      delayed_hit_edits::set_miss_message(p, a.text(0), a.text(1));
   });
}

} // namespace jasper::probe
