/// @file
/// The names of a battle's data that effect logic can use.
#pragma once

#include "battles/battle_project.h"
#include "battles/logic/logic_walker.h"
#include "compilers/effects/effect_catalog.h"

namespace jasper::battle_edits::logic_names
{

/// Every list of names, by its key.
NameLists lists(const BattleProject& project);

/// The names with their numbers, for the effect compiler. A battle that doesn't compile yet has one too.
effects::Catalog catalog(const BattleProject& project);

} // namespace jasper::battle_edits::logic_names
