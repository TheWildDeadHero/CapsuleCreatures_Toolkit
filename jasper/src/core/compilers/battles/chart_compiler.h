/// @file
/// Checks the types and the type chart.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/name_index.h"
#include "compilers/rulesets/pipeline_battle.h"

namespace jasper::battles
{

/// A type.
struct TypeInfo
{
   Codes name;
   int color;
};

/// A tier of the type chart.
struct TierInfo
{
   std::string name;
   std::string kind;    ///< "scale", "zero" (no effect) or "ko".
   int q8;              ///< A scaling tier's multiplier, 256 for x1.
   int exp;             ///< The same as a power of two, where the chart adds those.
   int message;         ///< The number of the message it says, or kNone8.

   /// Whether it scales the damage.
   bool is_scale() const;

   /// Its kind's number.
   int kind_id() const;
};

/// What a move does to a defender's types.
struct TypeEffect
{
   std::optional<std::string> decisive = {};   ///< The kind of a tier that decides alone.
   std::optional<int> tier = {};               ///< That tier's number.
   int exp = 0;                                ///< The joined power of two.
   int64_t q8 = kQ8One;                        ///< The joined multiplier.
   std::vector<int64_t> factors = {};          ///< The multipliers one by one.
};

struct ChartInfo
{
   std::vector<TierInfo> tiers;
   std::string combine;          ///< How the tiers of several types join.
   int above;                    ///< The number of the message above x1, or kNone8.
   int below;                    ///< The number of the message below x1, or kNone8.
   int types_per_species;
   int added_types;              ///< Types a battle may add to a creature.
   int type_count;
   std::vector<int> matchups;    ///< The tier of each matchup, attacker by attacker.

   /// The number of the way tiers join.
   int combine_id() const;

   /// What the pipelines know of the chart.
   ChartScale scale() const;

   /// What a move of a type does to a defender with some types.
   TypeEffect effect(int move_type, const std::vector<int>& defender) const;
};

namespace chart_compiler
{

inline constexpr const char* kScale = "scale";          ///< The kind of a tier that scales the damage.
inline constexpr const char* kZero = "zero";            ///< The kind of a tier without effect.
inline constexpr const char* kExponent = "exponent";    ///< The way of joining tiers that adds powers of two.
inline constexpr int kMaxTiers = 8;

/// The kinds of tiers and the ways to join them, by number.
const std::vector<std::string>& tier_kinds();
const std::vector<std::string>& combine_modes();

std::vector<TypeInfo> compile_types(const json::Array& entries, const std::string& where, const BattleTexts& texts);

/// Checks the chart; throws ManifestError.
/// @param messages  the battle's messages, by number
ChartInfo compile(const json::Value& value, const NameIndex& types, const std::string& where,
                  const std::vector<std::string>& messages);

/// The power of two of a multiplier, or nothing.
std::optional<int> exponent_of(int q8);

} // namespace chart_compiler

} // namespace jasper::battles
