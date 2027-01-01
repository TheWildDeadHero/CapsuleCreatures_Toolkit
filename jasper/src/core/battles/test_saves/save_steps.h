/// @file
/// The step counters of a test save.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::save_steps
{

/// The steps counted by step effect.
std::map<std::string, int64_t> of(const Document& save);

/// The same by the scripts' variables that hold them.
std::map<std::string, int64_t> variables(const Document& save);

/// Sets a counter; throws DocumentError.
void set(Document& save, const BattleProject& project, const std::string& name, int64_t steps);

std::vector<std::string> problems(const Document& save, const BattleProject& project);

} // namespace jasper::battle_edits::save_steps
