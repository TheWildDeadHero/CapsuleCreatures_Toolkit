/// @file
/// Binds a battle's ruleset to the numbers the battle can reach.
#pragma once

#include "compilers/rulesets/ruleset.h"

namespace jasper::battles
{

struct BattleInfo;

namespace pipeline_binder
{

/// @param fewest_records  the fewest creatures of a combination
BoundRuleset bind(const BattleInfo& battle, int fewest_records);

} // namespace pipeline_binder

} // namespace jasper::battles
