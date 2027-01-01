/// @file
/// What effect logic can use, for lists and hints: its hooks, points, functions, readings and words.
#pragma once

#include <optional>
#include <set>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/logic/logic_walker.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_refs.h"

namespace jasper::battle_edits
{

/// A hook or phase a handler can be for.
struct HookChoice
{
   const effects::HookSpec* hook;
   std::vector<std::string> owners;   ///< The kinds of owners of a battle that can have one.
   bool yields;                       ///< Whether it may wait for the player.

   bool is_phase() const;
   bool can_repeat() const;           ///< Whether it can run once for each foe.

   /// Everything about it, a line each.
   std::string text() const;
};

/// A calculation point of the ruleset.
struct PointChoice
{
   std::string name;
   int number;
   std::string holder;
   std::vector<std::string> sources;
   json::Array range;

   std::string text() const;
};

struct FunctionChoice
{
   std::string name;
   int least;                         ///< How many operands it takes.
   int most;
   std::string signature;
   std::string text;
};

/// Something logic can read fields of.
struct ReadSubject
{
   std::string name;
   const effects::RefTable* fields;
};

namespace logic_catalog
{

/// Stands for a value that isn't there.
inline constexpr const char* kNoValue = "-";

const std::vector<FunctionChoice>& functions();
const std::vector<ReadSubject>& subjects();

/// The hooks a battle's owners can have, or those of one kind of owner.
std::vector<HookChoice> hooks(const std::optional<std::string>& kind = std::nullopt);

std::vector<PointChoice> points(const BattleProject& project);

/// A call of a function to start from; throws DocumentError for an unknown one.
/// @param count  how many operands it gets, if it takes that many
std::string call(const std::string& name, int count);

/// Every word an expression can have, sorted.
std::vector<std::string> words(const BattleProject& project);

/// @name Words by what they are
///@{
const std::set<std::string>& context_words();
const std::set<std::string>& mode_words();
///@}

/// What the argument of a reading can be.
/// @param argument  the list its spec names; empty for none
std::vector<std::string> arguments(const NameLists& names, const std::string& argument);

/// Names with commas between them, or "-".
std::string listed(const std::vector<std::string>& names);

} // namespace logic_catalog

} // namespace jasper::battle_edits
