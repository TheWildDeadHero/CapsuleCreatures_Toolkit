/// @file
/// The highest level and rank of a battle's rules.
#pragma once

#include <string>

#include "battles/battle_project.h"

namespace jasper::battle_edits::level_rules
{

int64_t most(const BattleProject& project);
int64_t most_rank(const BattleProject& project);

/// Throws DocumentError for a level outside the rules.
void check(const BattleProject& project, int64_t level, const std::string& what = "level");

} // namespace jasper::battle_edits::level_rules
