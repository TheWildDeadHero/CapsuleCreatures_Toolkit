using Jade.Core.Battles;
using Jade.Core.Battles.Structure;

namespace Jade.Cli.Probes;

/// <summary>The steps on the rules of battles: stats, the type chart, stages, the turn, conditions and
/// recruiting.</summary>
internal static class BattleRuleSteps
{
   /// <summary>Adds the steps.</summary>
   public static void add(Dictionary<string, Func<BattleProject, BattleStepArguments, object?>> steps)
   {
      steps["stats.add_stat"] = BattleSteps.plain((p, a) => Stats.add(p, a.text(0), a.word(1), a.word(2), a.at(3)));
      steps["stats.remove_stat"] = BattleSteps.plain((p, a) => Stats.remove(p, a.text(0)));
      steps["stats.move_stat"] = BattleSteps.plain((p, a) => Stats.move(p, a.text(0), a.place(1)));
      steps["stats.rename_stat"] = (p, a) => Stats.rename(p, a.text(0), a.text(1));
      steps["stats.set_flag"] = BattleSteps.plain((p, a) => Stats.set_flag(p, a.text(0), a.text(1), a.flag(2)));
      steps["stats.set_text"] = BattleSteps.plain((p, a) => Stats.set_text(p, a.text(0), a.text(1), a.word(2)));

      steps["chart.add_tier"] = BattleSteps.plain((p, a) =>
         Chart.add_tier(p, a.text(0), a.some(1), a.word(2), a.word(3), a.at(4)));
      steps["chart.remove_tier"] = BattleSteps.plain((p, a) => Chart.remove_tier(p, a.text(0), a.word(1)));
      steps["chart.rename_tier"] = (p, a) => Chart.rename_tier(p, a.text(0), a.text(1));
      steps["chart.move_tier"] = BattleSteps.plain((p, a) => Chart.move_tier(p, a.text(0), a.place(1)));
      steps["chart.set_shade"] = BattleSteps.plain((p, a) => Chart.set_shade(p, a.text(0), a.word(1)));
      steps["chart.set_q8"] = BattleSteps.plain((p, a) => Chart.set_q8(p, a.text(0), a.number(1)));
      steps["chart.set_decisive"] = BattleSteps.plain((p, a) => Chart.set_decisive(p, a.text(0), a.word(1)));
      steps["chart.set_message"] = BattleSteps.plain((p, a) => Chart.set_tier_message(p, a.text(0), a.word(1)));
      steps["chart.set_option"] = BattleSteps.plain((p, a) => Chart.set_option(p, a.text(0), a.value(1)));
      steps["chart.set_matchup"] = BattleSteps.plain((p, a) => Chart.set_matchup(p, a.text(0), a.text(1), a.value(2)));

      steps["stages.add_stage"] = BattleSteps.plain((p, a) =>
         Stages.add(p, a.text(0), a.word(1), a.word(2), a.pair(3), a.at(4)));
      steps["stages.remove_stage"] = BattleSteps.plain((p, a) => Stages.remove(p, a.text(0)));
      steps["stages.move_stage"] = BattleSteps.plain((p, a) => Stages.move(p, a.text(0), a.place(1)));
      steps["stages.rename_stage"] = (p, a) => Stages.rename(p, a.text(0), a.text(1));
      steps["stages.set_label"] = BattleSteps.plain((p, a) => Stages.set_label(p, a.text(0), a.word(1)));
      steps["stages.set_stat"] = BattleSteps.plain((p, a) => Stages.set_stat(p, a.text(0), a.text(1)));
      steps["stages.set_range"] = BattleSteps.plain((p, a) => Stages.set_range(p, a.text(0), a.number(1), a.number(2)));
      steps["stages.set_mode"] = BattleSteps.plain((p, a) => Stages.set_mode(p, a.text(0), a.text(1), a.word(2)));
      steps["stages.set_entry"] = BattleSteps.plain((p, a) => Stages.set_entry(p, a.text(0), a.number(1), a.text(2)));

      steps["categories.set_type_category"] = BattleSteps.plain((p, a) =>
         Categories.set_type(p, a.text(0), a.text(1)));
      steps["categories.set_mode"] = BattleSteps.plain((p, a) => Categories.set_mode(p, a.text(0), a.word(1)));
      steps["categories.set_hit"] = BattleSteps.plain((p, a) => Categories.set_hit(p, a.flag(0), a.word(1)));
      steps["categories.set_hit_category"] = BattleSteps.plain((p, a) =>
         Categories.set_hit_type(p, a.text(0), a.text(1)));
      steps["categories.add_category"] = BattleSteps.plain((p, a) =>
         Categories.add(p, a.text(0), a.word(1), a.word(2), a.at(3)));
      steps["categories.set_damage"] = BattleSteps.plain((p, a) =>
         Categories.set_damage(p, a.text(0), a.word(1), a.word(2)));
      steps["categories.rename_category"] = (p, a) => BattleEntries.rename(p, "categories", a.text(0), a.text(1));
      steps["categories.remove_category"] = BattleSteps.plain((p, a) => Categories.remove(p, a.text(0)));
      steps["categories.move_category"] = BattleSteps.plain((p, a) =>
                                                            BattleEntries.move(p, "categories", a.text(0), a.place(1)));

      steps["flags.add_name"] = BattleSteps.plain((p, a) => Flags.add(p, a.text(0), a.text(1), a.at(2)));
      steps["flags.remove_name"] = BattleSteps.plain((p, a) => Flags.remove(p, a.text(0), a.text(1)));
      steps["flags.rename_name"] = (p, a) => Flags.rename(p, a.text(0), a.text(1), a.text(2));
      steps["flags.move_name"] = BattleSteps.plain((p, a) => Flags.move(p, a.text(0), a.text(1), a.place(2)));
      steps["flags.set_weather_suppress_tag"] = BattleSteps.plain((p, a) => Flags.set_suppress_tag(p, a.word(0)));

      steps["encounter_rules.set_rule"] = BattleSteps.plain((p, a) => EncounterRules.set_rule(p, a.text(0), a.text(1)));

      steps["conditions.add_record"] = BattleSteps.plain((p, a) =>
         Conditions.add(p, a.text(0), a.text(1), a.word(2), a.at(3)));
      steps["conditions.remove_record"] = BattleSteps.plain((p, a) => Conditions.remove(p, a.text(0), a.text(1)));
      steps["conditions.rename_record"] = (p, a) => Conditions.rename(p, a.text(0), a.text(1), a.text(2));
      steps["conditions.move_record"] = BattleSteps.plain((p, a) =>
         Conditions.move(p, a.text(0), a.text(1), a.place(2)));
      steps["conditions.set_field"] = BattleSteps.plain((p, a) =>
         Conditions.set(p, a.text(0), a.text(1), a.text(2), a.value(3)));
      steps["conditions.set_text"] = BattleSteps.plain((p, a) =>
         Conditions.set_text(p, a.text(0), a.text(1), a.text(2), a.word(3)));

      steps["recruit.enable"] = BattleSteps.plain((p, a) => Recruit.enable(p));
      steps["recruit.disable"] = BattleSteps.plain((p, a) => Recruit.disable(p));
      steps["recruit.set_checks"] = BattleSteps.plain((p, a) => Recruit.set_checks(p, a.number(0)));
      steps["recruit.set_rate"] = BattleSteps.plain((p, a) => Recruit.set_rate(p, a.word(0)));
      steps["recruit.set_item_role"] = BattleSteps.plain((p, a) => Recruit.set_item_role(p, a.word(0)));
      steps["recruit.set_owned"] = BattleSteps.plain((p, a) => Recruit.set_owned(p, a.text(0)));
      steps["recruit.set_status_bonus"] = BattleSteps.plain((p, a) =>
         Recruit.set_status_bonus(p, a.text(0), a.some(1)));
      steps["recruit.set_keep"] = BattleSteps.plain((p, a) => Recruit.set_keep(p, a.texts(0)));
      steps["recruit.set_refusal_consumes"] = BattleSteps.plain((p, a) => Recruit.set_refusals(p, a.texts(0)));
      steps["recruit.set_message"] = BattleSteps.plain((p, a) => Recruit.set_message(p, a.text(0), a.word(1)));
      steps["recruit.set_break_free"] = BattleSteps.plain((p, a) => Recruit.set_break_free(p, a.texts(0)));
      steps["recruit.add_pipeline"] = BattleSteps.plain((p, a) => Recruit.add_pipeline(p));
      steps["recruit.set_recruit_logic"] = BattleSteps.plain((p, a) =>
         Recruit.set_call(p, a.text(0), a.number(1), a.some(2)));

      steps["turn.set_bracket"] = BattleSteps.plain((p, a) => Turn.set_bracket(p, a.text(0), a.value(1)));
      steps["turn.set_choice"] = BattleSteps.plain((p, a) => Turn.set_choice(p, a.text(0), a.word(1)));
      steps["turn.set_effect_order"] = BattleSteps.plain((p, a) => Turn.set_effect_order(p, a.some_texts(0)));
      steps["turn.move_source"] = BattleSteps.plain((p, a) => Turn.move_source(p, a.text(0), a.place(1)));
      steps["turn.add_phase"] = BattleSteps.plain((p, a) => Turn.add_phase(p, a.text(0), a.at(1)));
      steps["turn.remove_phase"] = BattleSteps.plain((p, a) => Turn.remove_phase(p, a.place(0)));
      steps["turn.move_phase_to"] = BattleSteps.plain((p, a) => Turn.move_phase_to(p, a.place(0), a.place(1)));
      steps["turn.set_phase_sources"] = BattleSteps.plain((p, a) =>
         Turn.set_phase_sources(p, a.place(0), a.some_texts(1)));
      steps["turn.set_phase_each"] = BattleSteps.plain((p, a) => Turn.set_phase_each(p, a.place(0), a.word(1)));
      steps["turn.reset"] = BattleSteps.plain((p, a) => Turn.reset(p, a.text(0)));
      steps["turn.add_format"] = BattleSteps.plain((p, a) => Formats.add(p, a.text(0), a.word(1), a.at(2)));
      steps["turn.rename_format"] = (p, a) => BattleEntries.rename(p, "formats", a.text(0), a.text(1));
      steps["turn.remove_format"] = BattleSteps.plain((p, a) => Formats.remove(p, a.text(0)));
      steps["turn.move_format"] = BattleSteps.plain((p, a) => BattleEntries.move(p, "formats", a.text(0), a.place(1)));
      steps["turn.set_sides"] = BattleSteps.plain((p, a) =>
         Formats.set_sides(p, a.text(0), [(int)a.number(1), (int)a.number(2)]));
      steps["turn.set_place"] = BattleSteps.plain((p, a) =>
         Formats.set_place(p, a.text(0), a.text(1), a.place(2), a.number(3), a.number(4)));
      steps["turn.set_format_field"] = BattleSteps.plain((p, a) => Formats.set(p, a.text(0), a.text(1), a.value(2)));
   }
}
