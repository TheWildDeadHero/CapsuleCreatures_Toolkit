/// @file
/// The names battle logic can ask the field for: encounter methods, kinds of maps and battles, times of day.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::contexts
{

/// Each list with what logic reads it as.
const std::vector<std::pair<std::string, std::string>>& reads();

/// A list's names; the times of day are the clock's when the battle names none. Throws DocumentError for an unknown
/// list, as all here do.
std::vector<std::string> names(const BattleProject& project, const std::string& key);

/// Whether the battle has a list of its own.
bool is_given(const BattleProject& project, const std::string& key);

/// What uses a name.
std::vector<std::string> uses(const BattleProject& project, const std::string& key, const std::string& name);

/// Replaces a list; one name changed in its place is a rename. Throws DocumentError while a name taken out is used.
/// @param values  nothing takes the list away
/// @return the places that now say a new name
std::vector<std::string> set_names(const BattleProject& project, const std::string& key,
                                   const std::optional<std::vector<std::string>>& values);
std::vector<std::string> rename(const BattleProject& project, const std::string& key, const std::string& old,
                                const std::string& name);

/// Takes the names a world has. @return the lists that changed
std::vector<std::string> take_from(const BattleProject& project, const json::Object& world);

/// The lists that aren't the world's, for people.
std::vector<std::string> differences(const BattleProject& project, const json::Object& world);

/// The one name that changed in its place, or nothing.
std::optional<std::pair<std::string, std::string>> renamed(const std::vector<std::string>& before,
                                                           const std::vector<std::string>& after);

} // namespace jasper::battle_edits::contexts
