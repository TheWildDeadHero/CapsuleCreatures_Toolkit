/// @file
/// Parties that say how they fight with flags, as battles did before AI profiles.
#pragma once

#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::old_ai_flags
{

/// The parties with flags.
std::vector<std::string> parties(const BattleProject& project);

/// Turns the flags into profiles. Throws DocumentError or ManifestError.
/// @return what was done, a line each; none when the battle has profiles
std::vector<std::string> migrate(const BattleProject& project);

} // namespace jasper::battle_edits::old_ai_flags
