/// @file
/// A hit worked out step by step.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/previews/battler_view.h"
#include "ordered_map.h"

namespace jasper::battle_edits
{

/// The hit that is tried.
struct HitChoice
{
   BattlerChoice attacker;
   BattlerChoice defender;
   std::string move;
   int64_t roll = 0;                             ///< What every draw gives.
   bool is_critical = false;
   bool is_spread = false;
   std::optional<std::string> weather = {};
};

/// A step of the damage pipeline as it ran.
struct ShownStep
{
   int index;
   std::string variable;
   std::optional<int64_t> before;                ///< What a point's handlers were given.
   int64_t value;
   std::string text;
};

struct DamageTrace
{
   int64_t damage;
   std::optional<std::string> decisive;          ///< The kind of a tier that decided alone.
   OrderedMap<int64_t> inputs;
   std::vector<ShownStep> steps;
   std::string hit_type;
   std::string own_type;                         ///< The move's own type.
};

namespace damage_traces
{

/// Works a hit out; throws DocumentError.
DamageTrace of(const BattleProject& project, const HitChoice& hit);

/// The moves that do damage.
std::vector<std::string> moves_of(const battles::BattleInfo& battle);

/// The stages of the two stats a move uses: the attacker's, then the defender's.
std::pair<Bounds, Bounds> stages_of(const battles::BattleInfo& battle, const std::string& move);

} // namespace damage_traces

} // namespace jasper::battle_edits
