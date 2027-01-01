/// @file
/// The bag of a test save: items by pocket.
#pragma once

#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::save_bag
{

inline constexpr const char* kItem = "item";
inline constexpr const char* kCount = "count";

/// The pockets with their slots; the pointers last until the save changes.
std::vector<std::pair<std::string, std::vector<const json::Object*>>> of(const Document& save);

/// @name Changes; they throw DocumentError
///@{
void put(Document& save, const BattleProject& project, const std::string& item, int64_t count);
void take(Document& save, const std::string& item, int64_t count);
///@}

std::vector<std::string> problems(const Document& save, const BattleProject& project);

} // namespace jasper::battle_edits::save_bag
