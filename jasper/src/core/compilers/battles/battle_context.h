/// @file
/// What a battle can be about: the names effect logic reads its surroundings by.
#pragma once

#include <map>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper::battles::battle_context
{

inline constexpr const char* kKey = "battle_context";

/// @name The section's lists
///@{
inline constexpr const char* kEncounterMethods = "encounter_methods";
inline constexpr const char* kMapKinds = "map_kinds";
inline constexpr const char* kBattleKinds = "battle_kinds";
inline constexpr const char* kTimesOfDay = "times_of_day";
///@}

/// Lists of names.
using NameLists = std::map<std::string, std::vector<std::string>>;

/// The section's lists in order, with the most names of each.
const std::vector<std::pair<std::string, int>>& lists();

/// Checks the section; throws ManifestError.
/// @param clock_periods  the periods of the growth rules' clock, used where the section names none
NameLists compile(const json::Value& value, const std::vector<std::string>& clock_periods, const std::string& where);

/// Checks the lists a world has too: they must be the world's, in its order.
/// @param world  the world's lists; one it doesn't name is left out
void check_world(const NameLists& names, const NameLists& world, const std::string& where);

/// The constants for the game's code.
std::vector<std::string> write_ids(const NameLists& names, const std::string& source);

} // namespace jasper::battles::battle_context
