/// @file
/// The lists of states a battle has, and the fields each kind takes.
#pragma once

#include <string>
#include <utility>
#include <vector>

namespace jasper::battle_edits
{

/// How a field's value is checked.
enum class ConditionField
{
   Switch, Byte, Layers, Share, Odds, Skip, Turns, Types, Type, MoveFlag, Tags, Escalating, Duration, Counts, Clears,
   Chain, Bound,
};

struct ConditionKind
{
   std::string name;
   std::string list;
   int most;
   std::vector<std::pair<std::string, ConditionField>> fields;
   bool has_slots;                         ///< Whether its texts have fixed places.
   std::vector<std::string> slots;         ///< Those, or the ones usually shown.
   std::vector<std::string> arguments;     ///< The placeholders of its texts.

   std::vector<std::string> field_names() const;
};

namespace condition_kinds
{

inline constexpr const char* kStatus = "status";
inline constexpr const char* kVolatile = "volatile";
inline constexpr const char* kWeather = "weather";
inline constexpr const char* kSide = "side_condition";
inline constexpr const char* kField = "field_condition";

const std::vector<ConditionKind>& all();

/// @param name  one of the names above
const ConditionKind& of(const std::string& name);

} // namespace condition_kinds
} // namespace jasper::battle_edits
