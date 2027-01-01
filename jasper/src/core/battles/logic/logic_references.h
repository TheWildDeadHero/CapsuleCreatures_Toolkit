/// @file
/// Finds and renames the names effect logic uses, in the effect sources and in the manifests' point handlers.
#pragma once

#include <map>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/entry_tools.h"

namespace jasper::battle_edits::logic_references
{

/// The lists whose entries can have point handlers, with the kind of owner each is.
const std::vector<std::pair<std::string, std::string>>& point_owners();

/// Finds what uses a name of some lists. With a new name everything follows it, the bench scenarios too.
/// @return the places, for people
std::vector<std::string> follow(const BattleProject& project, const std::vector<std::string>& lists,
                                const std::string& old, const NewName& name = std::nullopt,
                                const std::string& label = "Rename");

/// The owners whose logic uses a name.
std::vector<std::string> users(const BattleProject& project, const std::string& list, const std::string& name);

/// How often logic uses each name of a list.
std::map<std::string, int> counts(const BattleProject& project, const std::string& list);

/// Places with the lines left out, each owner once.
std::vector<std::string> per_owner(const std::vector<std::string>& places);

} // namespace jasper::battle_edits::logic_references
