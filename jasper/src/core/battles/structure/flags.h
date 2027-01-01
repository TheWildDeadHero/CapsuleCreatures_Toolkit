/// @file
/// The flags of moves and the tags of conditions in a battle's structure.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/entry_tools.h"

namespace jasper::battle_edits::flags
{

/// @name The two lists
///@{
inline constexpr const char* kFlags = "move_flags";
inline constexpr const char* kTags = "tags";
///@}

/// What one of a list's names is called in messages.
std::string noun(const std::string& which);
int most(const std::string& which);
std::vector<std::string> names(const BattleProject& project, const std::string& which);

/// What uses a name; it says a new one for one.
std::vector<std::string> follow(const BattleProject& project, const std::string& which, const std::string& old,
                                const NewName& name = std::nullopt);

/// How often each name is used.
std::map<std::string, int> counts(const BattleProject& project, const std::string& which);

/// @name Changes
/// They throw DocumentError.
///@{
void add(const BattleProject& project, const std::string& which, const std::string& name,
         std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& which, const std::string& name);

/// @return how many places now say the new name
int rename(const BattleProject& project, const std::string& which, const std::string& old, const std::string& name);
void move(const BattleProject& project, const std::string& which, const std::string& name, int by);
///@}

/// The tag whose holders stop the weather, or nothing.
std::optional<std::string> suppress_tag(const BattleProject& project);
void set_suppress_tag(const BattleProject& project, const std::optional<std::string>& name);

} // namespace jasper::battle_edits::flags
