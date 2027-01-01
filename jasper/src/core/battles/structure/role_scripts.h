/// @file
/// The places of a game's scripts that name a role of the creature record.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::role_scripts
{

/// The statements and placeholders that use a role.
/// @param first_moved  the first custom role's ID that changes; statements with such an ID as a number count too
std::vector<std::string> users(const BattleProject& project, const std::string& name,
                               std::optional<int> first_moved = std::nullopt);

} // namespace jasper::battle_edits::role_scripts
