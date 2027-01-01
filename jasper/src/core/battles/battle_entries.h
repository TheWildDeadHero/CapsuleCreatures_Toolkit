/// @file
/// Adding, renaming, moving and removing the entries of a battle's lists, as moves and creatures.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::battle_entries
{

/// The entry of a kind; throws DocumentError without it, as all here do.
const json::Object& entry(const BattleProject& project, const std::string& kind, const std::string& name);

/// The same entry, to change. Ask for it again after anything else has read or changed the battle.
json::Object& edit_entry(const BattleProject& project, const std::string& kind, const std::string& name);

/// The list of a kind, to change; made when it isn't there.
json::Array& entries(const BattleProject& project, const std::string& kind);

/// A name no other entry has: the wanted one, or that with a number.
std::string unique_name(const BattleProject& project, const std::string& kind, const std::string& wanted);

/// The moves' keys with the bases of their resources.
std::vector<std::string> move_base_fields(const BattleProject& project);

/// An entry to add.
struct NewEntry
{
   std::string name;
   std::optional<std::string> copy_of = {};
   bool is_unique = false;                    ///< Whether a name that is taken gets a number.
};

/// @return its name
std::string add(const BattleProject& project, const std::string& kind, const NewEntry& wanted);

/// Renames an entry in all that names it. @return how many places
int rename(const BattleProject& project, const std::string& kind, const std::string& old, const std::string& name);
void remove(const BattleProject& project, const std::string& kind, const std::string& name);

/// @return whether it could move that far
bool move(const BattleProject& project, const std::string& kind, const std::string& name, int by);

/// Sets a value of an entry; null takes it away.
void set(const BattleProject& project, const std::string& kind, const std::string& name, const std::string& key,
         const json::Value& value);

} // namespace jasper::battle_edits::battle_entries
