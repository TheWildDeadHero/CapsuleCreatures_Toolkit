/// @file
/// The timed effects of the field in a battle's structure, and the items that start them.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/named_list.h"

namespace jasper::battle_edits
{

struct FieldEffectRow
{
   std::string name;
   std::string label;
   std::string unit;         ///< What it counts in.
   std::string stack;        ///< What a second one does.
   std::string expiry;       ///< What is said at its end.
   bool persists;
   std::string variable;     ///< The variable of the game that counts it.
   std::string end_script;   ///< The script the compiler makes for the end, or nothing.
   std::vector<std::string> users;
};

namespace field_effects
{

inline constexpr const char* kUnit = "unit";
inline constexpr const char* kStack = "stack";
inline constexpr const char* kExpiry = "expiry";
inline constexpr const char* kPersists = "persists";
inline constexpr int64_t kDefaultAmount = 100;
inline constexpr int64_t kMaxAmount = UINT16_MAX;

const NamedList& list();

std::vector<FieldEffectRow> rows(const BattleProject& project);

/// The effect logic that names one.
std::vector<std::string> users(const BattleProject& project, const std::string& name);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name, const std::optional<std::string>& unit = std::nullopt,
         std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& name);

/// @return the places that now say the new name
std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name);
void set_unit(const BattleProject& project, const std::string& name, const std::string& unit);
void set_stack(const BattleProject& project, const std::string& name, const std::string& stack);
void set_expiry(const BattleProject& project, const std::string& name, const std::string& message);
void set_persists(const BattleProject& project, const std::string& name, bool persists);
///@}

/// The effect an item starts when it is used in the field and how long, or nothing.
std::optional<std::pair<std::string, std::string>> of_item(const BattleProject& project, const std::string& item);

/// Lets an item start an effect when it is used in the field.
void set_of_item(BattleProject& project, const std::string& item, const std::string& effect, int64_t amount,
                 const std::string& label = "Item field effect");

} // namespace field_effects
} // namespace jasper::battle_edits
