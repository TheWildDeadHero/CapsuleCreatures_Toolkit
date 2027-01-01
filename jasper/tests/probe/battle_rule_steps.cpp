/// @file
/// Edits of battles for comparisons: rule steps (see battle_steps.h).
#include "battle_steps.h"

#include "battles/battle_entries.h"
#include "battles/structure/categories.h"
#include "battles/structure/chart.h"
#include "battles/structure/conditions.h"
#include "battles/structure/encounter_rules.h"
#include "battles/structure/flags.h"
#include "battles/structure/formats.h"
#include "battles/structure/recruit.h"
#include "battles/structure/stages.h"
#include "battles/structure/stats.h"
#include "battles/structure/turn.h"

namespace jasper::probe
{

using namespace battle_edits;

void add_rule_steps(BattleSteps& steps)
{
   steps["stats.add_stat"] = plain([](BattleProject& p, const Step& a)
   {
      stats::add(p, {a.text(0), a.word(1), a.word(2), a.at(3)});
   });
   steps["stats.remove_stat"] = plain([](BattleProject& p, const Step& a) { stats::remove(p, a.text(0)); });
   steps["stats.move_stat"] = plain([](BattleProject& p, const Step& a) { stats::move(p, a.text(0), a.place(1)); });
   steps["stats.rename_stat"] = telling([](BattleProject& p, const Step& a)
   {
      return stats::rename(p, a.text(0), a.text(1));
   });
   steps["stats.set_flag"] = plain([](BattleProject& p, const Step& a)
   {
      stats::set_flag(p, a.text(0), a.text(1), a.flag(2));
   });
   steps["stats.set_text"] = plain([](BattleProject& p, const Step& a)
   {
      stats::set_text(p, a.text(0), a.text(1), a.word(2));
   });
   steps["chart.add_tier"] = plain([](BattleProject& p, const Step& a)
   {
      chart::add_tier(p, {a.text(0), a.some(1), a.word(2), a.word(3), a.at(4)});
   });
   steps["chart.remove_tier"] = plain([](BattleProject& p, const Step& a)
   {
      chart::remove_tier(p, a.text(0), a.word(1));
   });
   steps["chart.rename_tier"] = telling([](BattleProject& p, const Step& a)
   {
      return chart::rename_tier(p, a.text(0), a.text(1));
   });
   steps["chart.move_tier"] = plain([](BattleProject& p, const Step& a)
   {
      chart::move_tier(p, a.text(0), a.place(1));
   });
   steps["chart.set_shade"] = plain([](BattleProject& p, const Step& a)
   {
      chart::set_shade(p, a.text(0), a.word(1));
   });
   steps["chart.set_q8"] = plain([](BattleProject& p, const Step& a) { chart::set_q8(p, a.text(0), a.number(1)); });
   steps["chart.set_decisive"] = plain([](BattleProject& p, const Step& a)
   {
      chart::set_decisive(p, a.text(0), a.word(1));
   });
   steps["chart.set_message"] = plain([](BattleProject& p, const Step& a)
   {
      chart::set_tier_message(p, a.text(0), a.word(1));
   });
   steps["chart.set_option"] = plain([](BattleProject& p, const Step& a)
   {
      chart::set_option(p, a.text(0), a.value(1));
   });
   steps["chart.set_matchup"] = plain([](BattleProject& p, const Step& a)
   {
      chart::set_matchup(p, a.text(0), a.text(1), a.value(2));
   });
   steps["stages.add_stage"] = plain([](BattleProject& p, const Step& a)
   {
      stages::add(p, {a.text(0), a.word(1), a.word(2), a.pair(3), a.at(4)});
   });
   steps["stages.remove_stage"] = plain([](BattleProject& p, const Step& a) { stages::remove(p, a.text(0)); });
   steps["stages.move_stage"] = plain([](BattleProject& p, const Step& a)
   {
      stages::move(p, a.text(0), a.place(1));
   });
   steps["stages.rename_stage"] = telling([](BattleProject& p, const Step& a)
   {
      return stages::rename(p, a.text(0), a.text(1));
   });
   steps["stages.set_label"] = plain([](BattleProject& p, const Step& a)
   {
      stages::set_label(p, a.text(0), a.word(1));
   });
   steps["stages.set_stat"] = plain([](BattleProject& p, const Step& a)
   {
      stages::set_stat(p, a.text(0), a.text(1));
   });
   steps["stages.set_range"] = plain([](BattleProject& p, const Step& a)
   {
      stages::set_range(p, a.text(0), a.number(1), a.number(2));
   });
   steps["stages.set_mode"] = plain([](BattleProject& p, const Step& a)
   {
      stages::set_mode(p, a.text(0), a.text(1), a.word(2));
   });
   steps["stages.set_entry"] = plain([](BattleProject& p, const Step& a)
   {
      stages::set_entry(p, a.text(0), a.number(1), a.text(2));
   });
   steps["categories.set_type_category"] = plain([](BattleProject& p, const Step& a)
   {
      categories::set_type(p, a.text(0), a.text(1));
   });
   steps["categories.set_mode"] = plain([](BattleProject& p, const Step& a)
   {
      categories::set_mode(p, a.text(0), a.word(1));
   });
   steps["categories.set_hit"] = plain([](BattleProject& p, const Step& a)
   {
      categories::set_hit(p, a.flag(0), a.word(1));
   });
   steps["categories.set_hit_category"] = plain([](BattleProject& p, const Step& a)
   {
      categories::set_hit_type(p, a.text(0), a.text(1));
   });
   steps["categories.add_category"] = plain([](BattleProject& p, const Step& a)
   {
      categories::add(p, a.text(0), {a.word(1), a.word(2)}, a.at(3));
   });
   steps["categories.set_damage"] = plain([](BattleProject& p, const Step& a)
   {
      categories::set_damage(p, a.text(0), {a.word(1), a.word(2)});
   });
   steps["categories.rename_category"] = telling([](BattleProject& p, const Step& a)
   {
      return battle_entries::rename(p, "categories", a.text(0), a.text(1));
   });
   steps["categories.remove_category"] = plain([](BattleProject& p, const Step& a)
   {
      categories::remove(p, a.text(0));
   });
   steps["categories.move_category"] = plain([](BattleProject& p, const Step& a)
   {
      battle_entries::move(p, "categories", a.text(0), a.place(1));
   });
   steps["flags.add_name"] = plain([](BattleProject& p, const Step& a)
   {
      flags::add(p, a.text(0), a.text(1), a.at(2));
   });
   steps["flags.remove_name"] = plain([](BattleProject& p, const Step& a)
   {
      flags::remove(p, a.text(0), a.text(1));
   });
   steps["flags.rename_name"] = telling([](BattleProject& p, const Step& a)
   {
      return flags::rename(p, a.text(0), a.text(1), a.text(2));
   });
   steps["flags.move_name"] = plain([](BattleProject& p, const Step& a)
   {
      flags::move(p, a.text(0), a.text(1), a.place(2));
   });
   steps["flags.set_weather_suppress_tag"] = plain([](BattleProject& p, const Step& a)
   {
      flags::set_suppress_tag(p, a.word(0));
   });
   steps["encounter_rules.set_rule"] = plain([](BattleProject& p, const Step& a)
   {
      encounter_rules::set_rule(p, a.text(0), a.text(1));
   });
   steps["conditions.add_record"] = plain([](BattleProject& p, const Step& a)
   {
      conditions::add(p, a.text(0), a.text(1), a.word(2), a.at(3));
   });
   steps["conditions.remove_record"] = plain([](BattleProject& p, const Step& a)
   {
      conditions::remove(p, a.text(0), a.text(1));
   });
   steps["conditions.rename_record"] = telling([](BattleProject& p, const Step& a)
   {
      return conditions::rename(p, a.text(0), a.text(1), a.text(2));
   });
   steps["conditions.move_record"] = plain([](BattleProject& p, const Step& a)
   {
      conditions::move(p, a.text(0), a.text(1), a.place(2));
   });
   steps["conditions.set_field"] = plain([](BattleProject& p, const Step& a)
   {
      conditions::set(p, a.text(0), a.text(1), a.text(2), a.value(3));
   });
   steps["conditions.set_text"] = plain([](BattleProject& p, const Step& a)
   {
      conditions::set_text(p, a.text(0), a.text(1), a.text(2), a.word(3));
   });
   steps["recruit.enable"] = plain([](BattleProject& p, const Step&) { recruit::enable(p); });
   steps["recruit.disable"] = plain([](BattleProject& p, const Step&) { recruit::disable(p); });
   steps["recruit.set_checks"] = plain([](BattleProject& p, const Step& a) { recruit::set_checks(p, a.number(0)); });
   steps["recruit.set_rate"] = plain([](BattleProject& p, const Step& a) { recruit::set_rate(p, a.word(0)); });
   steps["recruit.set_item_role"] = plain([](BattleProject& p, const Step& a)
   {
      recruit::set_item_role(p, a.word(0));
   });
   steps["recruit.set_owned"] = plain([](BattleProject& p, const Step& a) { recruit::set_owned(p, a.text(0)); });
   steps["recruit.set_status_bonus"] = plain([](BattleProject& p, const Step& a)
   {
      recruit::set_status_bonus(p, a.text(0), a.some(1));
   });
   steps["recruit.set_keep"] = plain([](BattleProject& p, const Step& a) { recruit::set_keep(p, a.texts(0)); });
   steps["recruit.set_refusal_consumes"] = plain([](BattleProject& p, const Step& a)
   {
      recruit::set_refusals(p, a.texts(0));
   });
   steps["recruit.set_message"] = plain([](BattleProject& p, const Step& a)
   {
      recruit::set_message(p, a.text(0), a.word(1));
   });
   steps["recruit.set_break_free"] = plain([](BattleProject& p, const Step& a)
   {
      recruit::set_break_free(p, a.texts(0));
   });
   steps["recruit.add_pipeline"] = plain([](BattleProject& p, const Step&) { recruit::add_pipeline(p); });
   steps["recruit.set_recruit_logic"] = plain([](BattleProject& p, const Step& a)
   {
      recruit::set_call(p, a.text(0), a.number(1), a.some(2));
   });
   steps["turn.set_bracket"] = plain([](BattleProject& p, const Step& a)
   {
      turn::set_bracket(p, a.text(0), a.value(1));
   });
   steps["turn.set_choice"] = plain([](BattleProject& p, const Step& a)
   {
      turn::set_choice(p, a.text(0), a.word(1));
   });
   steps["turn.set_effect_order"] = plain([](BattleProject& p, const Step& a)
   {
      turn::set_effect_order(p, a.some_texts(0));
   });
   steps["turn.move_source"] = plain([](BattleProject& p, const Step& a)
   {
      turn::move_source(p, a.text(0), a.place(1));
   });
   steps["turn.add_phase"] = plain([](BattleProject& p, const Step& a) { turn::add_phase(p, a.text(0), a.at(1)); });
   steps["turn.remove_phase"] = plain([](BattleProject& p, const Step& a) { turn::remove_phase(p, a.place(0)); });
   steps["turn.move_phase_to"] = plain([](BattleProject& p, const Step& a)
   {
      turn::move_phase_to(p, a.place(0), a.place(1));
   });
   steps["turn.set_phase_sources"] = plain([](BattleProject& p, const Step& a)
   {
      turn::set_phase_sources(p, a.place(0), a.some_texts(1));
   });
   steps["turn.set_phase_each"] = plain([](BattleProject& p, const Step& a)
   {
      turn::set_phase_each(p, a.place(0), a.word(1));
   });
   steps["turn.reset"] = plain([](BattleProject& p, const Step& a) { turn::reset(p, a.text(0)); });
   steps["turn.add_format"] = plain([](BattleProject& p, const Step& a)
   {
      formats::add(p, a.text(0), a.word(1), a.at(2));
   });
   steps["turn.rename_format"] = telling([](BattleProject& p, const Step& a)
   {
      return battle_entries::rename(p, "formats", a.text(0), a.text(1));
   });
   steps["turn.remove_format"] = plain([](BattleProject& p, const Step& a) { formats::remove(p, a.text(0)); });
   steps["turn.move_format"] = plain([](BattleProject& p, const Step& a)
   {
      battle_entries::move(p, "formats", a.text(0), a.place(1));
   });
   steps["turn.set_sides"] = plain([](BattleProject& p, const Step& a)
   {
      formats::set_sides(p, a.text(0), {a.place(1), a.place(2)});
   });
   steps["turn.set_place"] = plain([](BattleProject& p, const Step& a)
   {
      formats::set_place(p, a.text(0), a.text(1), a.place(2), {a.number(3), a.number(4)});
   });
   steps["turn.set_format_field"] = plain([](BattleProject& p, const Step& a)
   {
      formats::set(p, a.text(0), a.text(1), a.value(2));
   });
}

} // namespace jasper::probe
