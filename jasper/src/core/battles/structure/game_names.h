/// @file
/// The names of a battle's game: what its scripts declare, and what its world calls things.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// What a game's scripts declare.
struct DeclaredNames
{
   std::vector<std::string> scripts;
   std::vector<std::string> flags;
   std::vector<std::string> variables;
};

namespace game_names
{

/// What the game's scripts declare themselves; nothing at all for a battle without scripts.
DeclaredNames of_scripts(const BattleProject& project);

/// What an expression may ask, with the names the compiler makes for the battle data; nothing without readable scripts.
std::optional<DeclaredNames> of_expressions(const BattleProject& project);

/// The world's names by what a field action can target: "behavior", "object" and "tag".
std::map<std::string, std::vector<std::string>> of_world(const BattleProject& project);

} // namespace game_names
} // namespace jasper::battle_edits
