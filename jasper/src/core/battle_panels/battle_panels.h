/// @file
/// Every panel of the Battle page, in the order of its navigator.
#pragma once

#include <memory>
#include <vector>

#include "battle_panels/battle_panel.h"

namespace jasper::battle_edits::views
{

using BattlePanels = std::vector<std::unique_ptr<BattlePanel>>;

/// @name The panels of a part of the battle data; the page must outlive them
///@{
BattlePanels content_panels(BattlePage& page);
BattlePanels structure_panels(BattlePage& page);
BattlePanels logic_panels(BattlePage& page);
///@}

} // namespace jasper::battle_edits::views
