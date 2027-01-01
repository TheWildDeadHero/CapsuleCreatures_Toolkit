/// @file
/// Changes that are refused when the battle compiled before them and doesn't afterwards.
#pragma once

#include <functional>
#include <optional>
#include <string>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// Compiles a part of the battle; throws ManifestError when it is wrong.
using SectionCheck = std::function<void()>;

/// Makes a change, and refuses it (DocumentError) when it breaks the battle, or its section, that was right before.
/// @param section  compiles the section alone, so its problems show while something else is wrong; may be empty
void guarded(const BattleProject& project, const std::function<void()>& change, const SectionCheck& section = {});

/// What is wrong with a section, or nothing.
std::optional<std::string> problem_of(const SectionCheck& compile);

/// What is wrong with the ruleset for this battle, even while the battle has other problems; nothing when it is right.
std::optional<std::string> ruleset_problem(const BattleProject& project);

/// Refuses a removal after which the ruleset misses something.
/// @param what    what was removed
/// @param before  ruleset_problem() before it
void check_ruleset_kept(const BattleProject& project, const std::string& what,
                        const std::optional<std::string>& before);

/// Runs a change; throws DocumentError when something that had no problem has one afterwards.
void keep_valid(const std::function<std::optional<std::string>()>& problem, const std::function<void()>& change);

} // namespace jasper::battle_edits
