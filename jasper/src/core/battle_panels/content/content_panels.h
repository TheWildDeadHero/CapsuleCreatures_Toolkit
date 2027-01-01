/// @file
/// The panels of the battle's content: its creatures, moves, parties and texts.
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
std::unique_ptr<BattlePanel> species_panel(BattlePage& page);
std::unique_ptr<BattlePanel> moves_panel(BattlePage& page);
std::unique_ptr<BattlePanel> types_panel(BattlePage& page);
std::unique_ptr<BattlePanel> parties_panel(BattlePage& page);
std::unique_ptr<BattlePanel> presenters_panel(BattlePage& page);
std::unique_ptr<BattlePanel> passives_items_panel(BattlePage& page);
std::unique_ptr<BattlePanel> messages_panel(BattlePage& page);
std::unique_ptr<BattlePanel> data_panel(BattlePage& page);
std::unique_ptr<BattlePanel> test_save_panel(BattlePage& page);
///@}

} // namespace jasper::battle_edits::views
