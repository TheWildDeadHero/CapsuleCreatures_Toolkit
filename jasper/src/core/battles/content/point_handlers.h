/// @file
/// What an entry does at the points of the ruleset's pipelines.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct PointHandler
{
   std::string point;
   std::string code;
};

namespace point_handlers
{

inline constexpr const char* kAnnounce = "announce";
inline constexpr const char* kNewCode = "{ modify by 1; }";

/// The lists whose entries hold their handlers themselves; the others' are in the logic.
const std::vector<std::string>& in_manifest();

/// An entry of a list.
struct Owner
{
   std::string list;
   std::string name;
};

/// @name Reading
/// They throw DocumentError for an entry that isn't there.
///@{
bool is_announced(const BattleProject& project, const Owner& owner);

/// The points an entry of a list can handle.
std::vector<std::string> choices(const BattleProject& project, const std::string& list);
std::vector<PointHandler> of(const BattleProject& project, const Owner& owner);

/// What is wrong with a handler's code, or nothing.
std::optional<std::string> problem_of(const Owner& owner, const PointHandler& handler);
///@}

/// @name Changes
/// They throw DocumentError for what can't be.
///@{
void set_announced(const BattleProject& project, const Owner& owner, bool is_on);

/// @return the new handler's place
int add(BattleProject& project, const Owner& owner, const PointHandler& handler, std::optional<int> at = std::nullopt);

/// Changes the point or the code; nothing leaves it.
void set(BattleProject& project, const Owner& owner, int index, const std::optional<std::string>& point,
         const std::optional<std::string>& code);
void remove(BattleProject& project, const Owner& owner, int index);
bool move(BattleProject& project, const Owner& owner, int index, int by);
///@}

} // namespace point_handlers
} // namespace jasper::battle_edits
