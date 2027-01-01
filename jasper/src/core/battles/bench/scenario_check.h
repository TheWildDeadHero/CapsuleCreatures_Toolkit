/// @file
/// What is wrong with a scenario: its shape, and the names and numbers that the battle data has to know.
#pragma once

#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::scenario_check
{

/// @param project  the battle data, or null to check the shape alone
/// @return the problems, each with its place
std::vector<std::string> problems(const json::Object& scenario, const BattleProject* project = nullptr);

} // namespace jasper::battle_edits::scenario_check
