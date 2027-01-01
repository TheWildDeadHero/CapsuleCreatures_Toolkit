/// @file
/// The lines of a game's scripts that name something of its battle data.
#pragma once

#include <optional>
#include <regex>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "scripts/script_following.h"

namespace jasper::battle_edits::script_mentions
{

/// A text as a pattern that finds just it.
std::string pattern_of(const std::string& text);

/// The lines that match a pattern, as "FILE: line N".
/// @param skips_comments  whether what follows "//" doesn't count
std::vector<std::string> find(const BattleProject& project, const std::regex& pattern, bool skips_comments = false);

/// Renames what the battle data named in the scripts, and gives the changed places.
/// @param identifiers  flags, variables and scripts made from the name, renamed with it
std::vector<std::string> follow(BattleProject& project, const StatementName& where, const std::string& old,
                                const std::string& name, const std::vector<Renamed>& identifiers = {});

} // namespace jasper::battle_edits::script_mentions
