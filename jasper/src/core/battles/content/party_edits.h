/// @file
/// The creatures of parties, and who presents a party.
#pragma once

#include <string>

#include "battles/battle_project.h"

namespace jasper::battle_edits::party_edits
{

inline constexpr const char* kMembers = "members";
inline constexpr const char* kPresenters = "presenters";
inline constexpr const char* kSpecies = "species";
inline constexpr const char* kLevel = "level";

/// @name Changes
/// They throw DocumentError for what can't be.
///@{
/// @return the new member's place
int add(const BattleProject& project, const std::string& party, const std::string& species, int64_t level);
void remove(const BattleProject& project, const std::string& party, int index);
void attach(const BattleProject& project, const std::string& party, const std::string& presenter);
void detach(const BattleProject& project, const std::string& party, const std::string& presenter);
///@}

} // namespace jasper::battle_edits::party_edits
