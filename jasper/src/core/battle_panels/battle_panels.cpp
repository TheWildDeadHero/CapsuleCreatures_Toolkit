/// @file
/// See battle_panels.h.
#include "battle_panels/battle_panels.h"

#include "battle_panels/content/content_panels.h"
#include "battle_panels/logic/logic_panels.h"
#include "battle_panels/structure/structure_panels.h"

namespace jasper::battle_edits::views
{

namespace
{

using Maker = std::unique_ptr<BattlePanel> (*)(BattlePage& page);

BattlePanels made(BattlePage& page, const std::vector<Maker>& makers)
{
   BattlePanels panels;

   for (Maker make : makers)
   {
      panels.push_back(make(page));
   }

   return panels;
}

} // namespace

BattlePanels content_panels(BattlePage& page)
{
   return made(page, {species_panel, moves_panel, types_panel, parties_panel, presenters_panel, passives_items_panel,
                      messages_panel, data_panel, test_save_panel});
}

BattlePanels structure_panels(BattlePage& page)
{
   return made(page, {record_panel, stats_panel, resources_panel, passive_slots_panel, species_fields_panel,
                      pockets_panel, recruit_panel, context_panel, unowned_roll_panel, storage_panel, stages_panel,
                      categories_panel, chart_panel, flags_panel, conditions_panel, delayed_hits_panel, formats_panel,
                      turn_panel, progression_panel, growth_panel, field_effects_panel, encounter_rules_panel,
                      field_actions_panel, combination_panel, step_effects_panel, nursery_panel, calls_panel,
                      terms_panel, battle_code_page_panel});
}

BattlePanels logic_panels(BattlePage& page)
{
   return made(page, {effects_panel, formulas_panel, pipelines_panel, ai_panel, bench_panel});
}

} // namespace jasper::battle_edits::views
