/// @file
/// Hits that land turns after their move.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/named_list.h"

namespace jasper::battle_edits
{

struct DelayedHitRow
{
   std::string name;
   std::vector<std::string> at_use;    ///< What is taken from the turn the move was used.
   bool is_typed;
   bool is_crit;
   int64_t accuracy;                   ///< 0: it always lands.
   std::string miss_message;
   std::vector<std::string> users;
};

namespace delayed_hit_edits
{

const NamedList& list();
std::vector<DelayedHitRow> rows(const BattleProject& project);
std::vector<std::string> users(const BattleProject& project, const std::string& name);
std::vector<std::string> message_choices(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the hits then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name, std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& name);

/// @return the places that say the new name
std::vector<std::string> rename(const BattleProject& project, const std::string& old, const std::string& name);
void set_at_use(const BattleProject& project, const std::string& name, const std::vector<std::string>& values);
void set_flag(const BattleProject& project, const std::string& name, const std::string& flag, bool value);
void set_accuracy(const BattleProject& project, const std::string& name, int64_t accuracy);
void set_miss_message(const BattleProject& project, const std::string& name, const std::string& key);
///@}

} // namespace delayed_hit_edits
} // namespace jasper::battle_edits
