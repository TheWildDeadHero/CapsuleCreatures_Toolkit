/// @file
/// Checks a battle's rules and what its formulas must take.
#pragma once

#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/content_info.h"
#include "compilers/battles/name_index.h"

namespace jasper::battles
{

/// The rules.
struct RulesInfo
{
   int stat_cap = 0;
   int level_max = 0;
   int rank_max = 0;
   int self_hit_power = 0;
   int self_hit_category = 0;
   int fallback_move = kNone16;          ///< The move of a creature that can't pay for any, or kNone16.
};

namespace rules_compiler
{

inline constexpr int kDefaultLevelMax = 255;
inline constexpr int kMinLevelMax = 2;
inline constexpr int kMaxLevelMax = 255;
inline constexpr int kDefaultRankMax = 1;

/// The most a party gives: six of them add up inside 32 bits.
inline constexpr int kMaxReward = INT32_MAX / turn_compiler::kMaxParties;

/// The inputs of the stat formulas that come from a creature's record, with their roles.
const std::vector<std::pair<std::string, std::string>>& stat_input_roles();

/// Checks the rules; throws ManifestError.
RulesInfo compile(const json::Value& value, const json::Array& category_entries,
                  const std::vector<CategoryInfo>& categories, const NameIndex& category_names,
                  const NameIndex& move_names, const std::string& where);

/// Refuses a ruleset whose inputs don't take what the battle passes, and finds what the stats reach.
void check_ranges(const Ruleset& ruleset, const std::string& ruleset_name, const RulesInfo& rules,
                  const std::vector<SpeciesInfo>& species, const std::vector<PartyInfo>& parties,
                  const RecordLayout& layout, std::vector<StatInfo>& stats, const std::vector<TraitInfo>& traits);

/// Refuses an input that doesn't cover a range.
/// @param why  where values in that range come from
void check_input(const Ruleset& ruleset, const std::string& ruleset_name, const std::string& input,
                 const Bounds& need, const std::string& why);

} // namespace rules_compiler

} // namespace jasper::battles
