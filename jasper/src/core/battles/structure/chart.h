/// @file
/// The chart of a battle's types: its tiers and what each type does to another.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battle_edits
{

/// A tier as it is edited.
struct TierRow
{
   int index;
   std::optional<std::string> name;
   std::string kind;
   std::optional<int64_t> q8;            ///< Its multiplier with 8 bits after the point, for a scaling one.
   std::optional<int> exponent;          ///< The power of two it is, if it is one.
   std::optional<std::string> message;
   int uses;                             ///< How many cells have it.
   bool is_default;
   std::optional<std::string> shade;     ///< Its color in the grid.

   std::optional<double> factor() const;
};

struct ChartOptions
{
   std::optional<std::string> combine;
   std::optional<std::string> usual;
   bool is_default_given;
   int64_t types_per_species;
   int64_t added_types;
   std::optional<std::string> above;
   std::optional<std::string> below;
};

/// A tier to add.
struct NewTier
{
   std::string name;
   std::optional<int64_t> q8 = {};
   std::optional<std::string> decisive = {};
   std::optional<std::string> message = {};
   std::optional<int> at = {};
};

namespace chart
{

inline constexpr const char* kKey = "chart";
inline constexpr const char* kDefault = "default";
inline constexpr const char* kCombine = "combine";
inline constexpr const char* kAbove = "above";
inline constexpr const char* kBelow = "below";
inline constexpr const char* kTypesPerSpecies = "types_per_species";
inline constexpr const char* kAddedTypes = "added_types";
inline constexpr const char* kTiers = "tiers";
inline constexpr const char* kMessages = "messages";
inline constexpr const char* kScale = "scale";
inline constexpr int kMaxTypes = ruleset_limits::kMaxTypesPer;

/// What a tier that decides the result alone can do.
const std::vector<std::string>& decisive_kinds();
std::vector<std::string> message_keys(const BattleProject& project);
std::vector<std::string> tier_names(const BattleProject& project);

/// A tier; throws DocumentError without it.
const json::Object& tier(const BattleProject& project, const std::string& name);
std::optional<std::string> default_tier(const BattleProject& project);
ChartOptions options(const BattleProject& project);

/// The tier a cell's value is, by name or by multiplier.
std::optional<std::string> tier_of(const BattleProject& project, const json::Value& value);

/// What a type does to another: a tier, or what the cell says when it is no tier.
json::Value matchup(const BattleProject& project, const std::string& attacker, const std::string& defender);
std::vector<TierRow> tiers(const BattleProject& project);
std::vector<std::string> type_names(const BattleProject& project);

/// @name Changes; they throw DocumentError
///@{
void add_tier(const BattleProject& project, const NewTier& wanted);

/// @param replacement  the tier its cells take
void remove_tier(const BattleProject& project, const std::string& name,
                 const std::optional<std::string>& replacement = std::nullopt);

/// @return how many cells say the new name
int rename_tier(const BattleProject& project, const std::string& old, const std::string& name);
void move_tier(const BattleProject& project, const std::string& name, int by);
void set_shade(const BattleProject& project, const std::string& name, const std::optional<std::string>& shade);
void set_q8(const BattleProject& project, const std::string& name, int64_t q8);

/// @param kind  nothing for a scaling tier
void set_decisive(const BattleProject& project, const std::string& name, const std::optional<std::string>& kind);
void set_tier_message(const BattleProject& project, const std::string& name,
                      const std::optional<std::string>& message);
void set_option(const BattleProject& project, const std::string& key, const json::Value& value);
void set_matchup(const BattleProject& project, const std::string& attacker, const std::string& defender,
                 const json::Value& value);
///@}

/// The tier some steps on from a cell's.
std::string step_tier(const BattleProject& project, const std::string& attacker, const std::string& defender, int by);

/// Renames a type in the chart. @return whether it was there
bool follow_type(const BattleProject& project, const std::string& old, const NewName& name);
void drop_type(const BattleProject& project, const std::string& name);

} // namespace chart
} // namespace jasper::battle_edits
