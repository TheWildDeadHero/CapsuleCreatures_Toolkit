/// @file
/// The slots a creature's passives are in.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct PassiveSlotRow
{
   int index;
   std::string name;
   bool is_rolled;      ///< Whether a new creature can get it.
   int species;         ///< How many creatures fill it.
   int members;         ///< How many members of parties have it.
};

namespace passive_slots
{

inline constexpr const char* kKey = "passive_slots";

/// Whether the structure lists them; else there is one.
bool is_stated(const BattleProject& project);
std::vector<std::string> names(const BattleProject& project);
std::vector<PassiveSlotRow> rows(const BattleProject& project);

/// The highest slot a record holds, or nothing when it holds none.
std::optional<int64_t> selector_max(const BattleProject& project);

/// What fills or has a slot. Throws DocumentError for an unknown slot, as all here do.
std::vector<std::string> users(const BattleProject& project, const std::string& name);

/// @name Changes
/// They throw DocumentError and change nothing when the slots then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name, bool is_rolled = true,
         std::optional<int> at = std::nullopt);

/// @return what had it
std::vector<std::string> remove(const BattleProject& project, const std::string& name);
void rename(const BattleProject& project, const std::string& old, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);
void set_rolled(const BattleProject& project, const std::string& name, bool is_rolled);
///@}

/// What a change does to saved creatures, or nothing. @param by  how far it moves; nothing for a removal
std::optional<std::string> saved_records_warning(const BattleProject& project, const std::string& name,
                                                 std::optional<int> by = std::nullopt);
std::string budget(const BattleProject& project);

} // namespace passive_slots
} // namespace jasper::battle_edits
