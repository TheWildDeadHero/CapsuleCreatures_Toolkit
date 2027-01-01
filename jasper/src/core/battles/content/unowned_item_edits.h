/// @file
/// The items creatures without an owner may hold, and the draw for them.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::unowned_item_edits
{

inline constexpr const char* kItem = "item";
inline constexpr const char* kChance = "chance";

/// A chance as a percentage, or the value as it is when it is no chance.
std::string chance_text(const json::Value& value);

/// The items of a species.
std::vector<const json::Object*> of(const BattleProject& project, const std::string& species);
std::string describe(const BattleProject& project, const std::string& species);

/// The size of the draw, if given, and where nothing lies in it.
std::pair<std::optional<int64_t>, std::string> roll(const BattleProject& project);

/// The draw in a few words, or nothing.
std::string draw_text(const BattleProject& project);

/// How many outcomes the draw has now, or nothing while the battle does not compile or has none.
std::optional<int64_t> draw_size(const BattleProject& project);

/// The whole draw, a line for each species.
std::vector<std::string> draw_lines(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void set(const BattleProject& project, const std::string& species, const std::string& item, const json::Value& chance);
void remove(const BattleProject& project, const std::string& species, const std::string& item);
void move(const BattleProject& project, const std::string& species, const std::string& item, int by);
void set_roll(const BattleProject& project, std::optional<int64_t> out_of, const std::string& empty);
///@}

} // namespace jasper::battle_edits::unowned_item_edits
