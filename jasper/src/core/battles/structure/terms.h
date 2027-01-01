/// @file
/// The words a game has for what battles are made of: "move", "item" and so on.
#pragma once

#include <optional>
#include <string>

#include "battles/battle_project.h"
#include "compilers/battle_terms.h"
#include "ordered_map.h"

namespace jasper::battle_edits
{

/// A word for one and for several.
using TermWords = battle_terms::Term;

namespace terms
{

inline constexpr const char* kKey = battle_terms::kSection;

/// The engine's words by concept.
const OrderedMap<TermWords>& usual();

/// Whether the battle has a word of its own.
bool is_own(const BattleProject& project, const std::string& concept_name);

/// The battle's words.
OrderedMap<TermWords> all(const BattleProject& project);
std::string word(const BattleProject& project, const std::string& concept_name, bool many = false);

/// The word for a kind of entry (see battle_kinds).
std::string kind_word(const BattleProject& project, const std::string& kind, bool many = false);

/// The plural the battle's rule makes.
std::string plural_of(const BattleProject& project, const std::string& one);

/// The plural rule the battle chooses, or nothing.
std::optional<std::string> rule(const BattleProject& project);

/// @name Changes; they throw DocumentError
///@{
void set_rule(const BattleProject& project, const std::optional<std::string>& rule);

/// @param one   nothing for the engine's words
/// @param many  nothing for the plural the rule makes
void set(const BattleProject& project, const std::string& concept_name, const std::optional<std::string>& one,
         const std::optional<std::string>& many = std::nullopt);
///@}

} // namespace terms

} // namespace jasper::battle_edits
