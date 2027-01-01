/// @file
/// When effect logic runs: who can have it, the hooks, a move's phases and the calculation points.
#pragma once

#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "ordered_map.h"

namespace jasper::effects
{

/// A moment at which the engine runs handlers.
struct HookSpec
{
   std::string name;
   std::vector<std::string> owners;         ///< The kinds of owners that can have one.
   std::string binds;                       ///< What the battlers and the value are, for people.
   std::optional<Bounds> value = {};        ///< The range of the value it carries.
   std::vector<std::string> results = {};   ///< The verdicts it can give.
   std::string draws = {};                  ///< When random numbers are drawn, for people.
   bool is_pure = false;                    ///< Whether the handlers may only compute.
};

namespace hooks
{

/// @name Names
///@{
inline constexpr const char* kPerFoe = "per_foe";
inline constexpr const char* kGlobal = "global";
inline constexpr const char* kMove = "move";
inline constexpr const char* kCombine = "combine";
inline constexpr const char* kSteps = "steps";
inline constexpr const char* kRecruited = "recruited";
inline constexpr const char* kEncounter = "encounter";
inline constexpr const char* kEncounterMade = "encounter_made";
///@}

/// The kinds of owners, with the battle's list each is from (empty for the global rules).
const OrderedMap<std::string>& owner_kinds();

/// The kinds of owners that are conditions.
const std::vector<std::string>& condition_kinds();

/// The kinds of which a battler has one at most.
const std::vector<std::string>& single_kinds();

const std::vector<std::string>& move_phases();

/// @name What may wait for the player or for an animation
///@{
const std::vector<std::string>& yield_phases();
const std::vector<std::string>& yield_hooks();
///@}

/// The hooks that can run once for each foe.
const std::vector<std::string>& per_foe_hooks();

/// Every hook, in the engine's order.
const std::vector<HookSpec>& all();

/// The calculation points of the usual battle, with the range of what each changes.
const OrderedMap<Bounds>& points();

/// The number of a hook, or -1.
int number(std::string_view name);

/// A hook, or null.
const HookSpec* find(std::string_view name);

} // namespace hooks

} // namespace jasper::effects
