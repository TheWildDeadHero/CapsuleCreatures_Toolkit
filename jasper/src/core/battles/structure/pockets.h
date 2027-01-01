/// @file
/// The pockets of the bag.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct PocketRow
{
   std::string name;
   std::string label;
   int64_t capacity;
   int64_t quantity_max;
   std::string sort;
   int64_t first;          ///< The bag slot it starts at.
   int items;              ///< How many items go in it.
};

namespace pockets
{

inline constexpr const char* kKey = "pockets";
inline constexpr const char* kQuantity = "quantity_max";
inline constexpr const char* kCapacity = "capacity";
inline constexpr const char* kSort = "sort";
inline constexpr int64_t kNewCapacity = 20;
inline constexpr int64_t kMost = UINT16_MAX;   ///< Of slots and of each item.

std::vector<std::string> names(const BattleProject& project);
std::vector<PocketRow> rows(const BattleProject& project);

/// The items that go in a pocket.
std::vector<std::string> users(const BattleProject& project, const std::string& name);

/// @name Changes
/// They throw DocumentError and change nothing when the pockets then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name, const std::optional<std::string>& label = std::nullopt,
         int64_t capacity = kNewCapacity, std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& name);
void rename(const BattleProject& project, const std::string& old, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);

/// @param field  kLabel, kCapacity, kQuantity or kSort
void set(const BattleProject& project, const std::string& name, const std::string& field, const json::Value& value);

/// Puts a pocket's items in another, or in none.
void move_items(const BattleProject& project, const std::string& from, const std::optional<std::string>& to);
///@}

/// What the pockets take of the platforms' room, and whether it is too much.
std::pair<std::string, bool> budget(const BattleProject& project);

} // namespace pockets
} // namespace jasper::battle_edits
