/// @file
/// The moves, passives, items, species and parties of a compiled battle.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/logic_owner.h"
#include "compilers/battles/resource_compiler.h"
#include "ordered_map.h"

namespace jasper::battles
{

/// A place for a passive a species has.
struct PassiveSlot
{
   std::string name;
   bool rolled;                          ///< Whether a new creature may draw it.
};

/// A number every species has.
struct SpeciesField
{
   std::string name;
   int width;                            ///< Its bits.
   std::vector<std::string> values;      ///< Names of its values, from 0 on.
   int usual = 0;                        ///< The value where nothing is said.

   /// Its highest value.
   int max() const;
};

/// What the opponents' choice of moves knows about a move's logic.
struct DamageHints
{
   int64_t amount = 0;                   ///< The hit points it takes.
   int levels = 0;                       ///< How often it takes the user's level.
   int share = 0;                        ///< The share of the target's hit points it takes, of 256.
};

/// A move.
struct MoveInfo : LogicOwner
{
   bool formula;                         ///< Whether it runs the damage pipeline.
   int type;
   int category;
   int power;
   int accuracy;                         ///< 0: it always hits.
   std::vector<int> bases;               ///< The bases of its own pools.
   std::vector<MoveCost> cost;
   int priority;                         ///< Its bracket.
   int target;                           ///< The number of what it is aimed at.
   int flags;
   int crit_stage;                       ///< What it adds to the critical hit stage.
   int statuses;                         ///< How many statuses it inflicts.
   DamageHints hints;                    ///< What is known about its fixed damage.
};

/// A passive or an item, for its logic.
struct HolderInfo : LogicOwner
{
   bool announce = true;                 ///< Whether its name is shown when it acts.
};

/// A move a species learns.
struct LearnedMove
{
   int level;
   int move;
};

/// A species.
struct SpeciesInfo
{
   std::string name;
   Codes text;                                    ///< Its name in the game.
   uint32_t key;                                  ///< Its asset key.
   std::optional<std::vector<int>> teachable;     ///< The moves it can be taught, or nothing when it says nothing.
   uint32_t front;                                ///< The key of its front picture.
   uint32_t back;                                 ///< The key of its back picture.
   std::vector<int> base_stats;
   std::vector<int> types;                        ///< Its types, filled up with kNone8.
   std::vector<int> passives;                     ///< The passive of each slot.
   int growth;                                    ///< The number of its growth curve.
   int exp_yield;                                 ///< The experience it gives.
   std::vector<LearnedMove> learnset;             ///< In the order of their levels.
   OrderedMap<int> fields;                        ///< The values of the species fields.
};

/// A creature of a party.
struct MemberInfo
{
   int species;
   int item;                             ///< Its held item, or kNone16.
   std::vector<int> moves;               ///< Filled up with kNone16.
   int level;
   int passive;                          ///< The number of its passive slot.
   int genes;                            ///< The same for every stat.
   int trait;
};

/// A party of an opponent.
struct PartyInfo
{
   /// The flag of a battle that can't be left.
   static constexpr int kNoEscape = 2;

   Codes name;
   std::vector<MemberInfo> members;
   std::vector<int> presenters;          ///< Filled up with kNone8.
   int reward;                           ///< The money it gives.
   int profile;                          ///< The number of its AI profile.
   int rank;
   int flags;
   std::vector<int> items;               ///< The items it uses, filled up with 0.
   json::Array item_names;
};

} // namespace jasper::battles
