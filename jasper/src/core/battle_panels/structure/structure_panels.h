/// @file
/// The panels of the battle's structure: what its records, chart, turn and systems are made of.
#pragma once

#include <memory>

namespace jasper
{

class BattlePage;

} // namespace jasper

namespace jasper::battle_edits::views
{

class BattlePanel;

/// @name One panel each; the page must outlive it
///@{
std::unique_ptr<BattlePanel> record_panel(BattlePage& page);
std::unique_ptr<BattlePanel> stats_panel(BattlePage& page);
std::unique_ptr<BattlePanel> resources_panel(BattlePage& page);
std::unique_ptr<BattlePanel> passive_slots_panel(BattlePage& page);
std::unique_ptr<BattlePanel> species_fields_panel(BattlePage& page);
std::unique_ptr<BattlePanel> pockets_panel(BattlePage& page);
std::unique_ptr<BattlePanel> recruit_panel(BattlePage& page);
std::unique_ptr<BattlePanel> context_panel(BattlePage& page);
std::unique_ptr<BattlePanel> unowned_roll_panel(BattlePage& page);
std::unique_ptr<BattlePanel> storage_panel(BattlePage& page);
std::unique_ptr<BattlePanel> stages_panel(BattlePage& page);
std::unique_ptr<BattlePanel> categories_panel(BattlePage& page);
std::unique_ptr<BattlePanel> chart_panel(BattlePage& page);
std::unique_ptr<BattlePanel> flags_panel(BattlePage& page);
std::unique_ptr<BattlePanel> conditions_panel(BattlePage& page);
std::unique_ptr<BattlePanel> delayed_hits_panel(BattlePage& page);
std::unique_ptr<BattlePanel> formats_panel(BattlePage& page);
std::unique_ptr<BattlePanel> turn_panel(BattlePage& page);
std::unique_ptr<BattlePanel> progression_panel(BattlePage& page);
std::unique_ptr<BattlePanel> growth_panel(BattlePage& page);
std::unique_ptr<BattlePanel> field_effects_panel(BattlePage& page);
std::unique_ptr<BattlePanel> encounter_rules_panel(BattlePage& page);
std::unique_ptr<BattlePanel> field_actions_panel(BattlePage& page);
std::unique_ptr<BattlePanel> combination_panel(BattlePage& page);
std::unique_ptr<BattlePanel> step_effects_panel(BattlePage& page);
std::unique_ptr<BattlePanel> nursery_panel(BattlePage& page);
std::unique_ptr<BattlePanel> calls_panel(BattlePage& page);
std::unique_ptr<BattlePanel> terms_panel(BattlePage& page);
std::unique_ptr<BattlePanel> battle_code_page_panel(BattlePage& page);
///@}

} // namespace jasper::battle_edits::views
