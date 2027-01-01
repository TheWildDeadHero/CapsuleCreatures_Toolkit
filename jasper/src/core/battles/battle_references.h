/// @file
/// Everything in a battle that names one of its entries.
#pragma once

#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::battle_references
{

/// The places that name an entry. With a new name they follow it, in the logic, the test battles, the bestiary and
/// the plugins' data too.
/// @param kind  the entry's list
std::vector<std::string> follow(const BattleProject& project, const std::string& kind, const std::string& old,
                                const NewName& name = std::nullopt);

} // namespace jasper::battle_edits::battle_references
