/// @file
/// The storage boxes of a battle's structure.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::storage
{

inline constexpr const char* kCount = "box_count";
inline constexpr const char* kSize = "box_size";
inline constexpr int64_t kNewCount = 8;
inline constexpr int64_t kNewSize = 30;

/// Whether the structure has boxes.
bool is_stated(const BattleProject& project);

/// How many boxes there are and how many slots each has; 0 without boxes.
std::pair<int64_t, int64_t> sizes(const BattleProject& project);

/// The name all boxes share, with a place for the number; nothing when each has its own.
std::optional<std::string> pattern(const BattleProject& project);
std::vector<std::string> names(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void enable(const BattleProject& project, int64_t count = kNewCount, int64_t size = kNewSize);
void disable(const BattleProject& project);

/// @param field  kCount or kSize
void set(const BattleProject& project, const std::string& field, int64_t value);
void set_pattern(const BattleProject& project, const std::string& text);

/// @param box  its place, from 0
void rename(const BattleProject& project, int box, const std::string& name);
///@}

/// What the boxes take of the platforms' room, and whether it is too much.
std::pair<std::string, bool> budget(const BattleProject& project);

} // namespace jasper::battle_edits::storage
