/// @file
/// Battle data as older versions wrote it: fixed stages and a chart of multipliers.
#pragma once

#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::old_forms
{

/// Whether the battle has any of them.
bool are_used(const BattleProject& project);

/// Writes them as this version does. @return the parts that changed
std::vector<std::string> migrate(const BattleProject& project);

} // namespace jasper::battle_edits::old_forms
