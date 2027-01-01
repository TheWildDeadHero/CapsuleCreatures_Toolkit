/// @file
/// The moves species learn and can be taught.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::learnsets
{

inline constexpr const char* kKey = "learnset";
inline constexpr const char* kTeachable = "teachable";

/// The levels and moves of a species.
std::vector<std::pair<int64_t, std::string>> of(const json::Object& species);

/// The moves it can be taught, or nothing when it says nothing.
std::optional<std::vector<std::string>> teachable(const BattleProject& project, const std::string& species);

/// @name Changes
/// They throw DocumentError for what can't be.
///@{
void learn(const BattleProject& project, const std::string& species, int64_t level, const std::string& move);

/// @param level  nothing for every level
/// @return how many entries it took away
int forget(const BattleProject& project, const std::string& species, const std::string& move,
           std::optional<int64_t> level = std::nullopt);
void set_teachable(const BattleProject& project, const std::string& species, const std::string& move, bool is_on);
///@}

} // namespace jasper::battle_edits::learnsets
