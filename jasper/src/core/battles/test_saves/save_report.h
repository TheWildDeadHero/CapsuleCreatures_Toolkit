/// @file
/// The room a game's save takes on its strictest platform.
#pragma once

#include <string>
#include <utility>

#include "battles/battle_project.h"

namespace jasper::battle_edits::save_report
{

/// The size of a full save in words, and whether it is too much.
std::pair<std::string, bool> of(const BattleProject& project);

} // namespace jasper::battle_edits::save_report
