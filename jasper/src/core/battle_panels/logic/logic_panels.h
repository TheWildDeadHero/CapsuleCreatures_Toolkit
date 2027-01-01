/// @file
/// The panels of the Battle page for a game's logic: its effects, formulas and pipelines, the AI and the test bench.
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
std::unique_ptr<BattlePanel> effects_panel(BattlePage& page);
std::unique_ptr<BattlePanel> formulas_panel(BattlePage& page);
std::unique_ptr<BattlePanel> pipelines_panel(BattlePage& page);
std::unique_ptr<BattlePanel> ai_panel(BattlePage& page);
std::unique_ptr<BattlePanel> bench_panel(BattlePage& page);
///@}

} // namespace jasper::battle_edits::views
