/// @file
/// The resources of a battle's structure, as hit points and uses of moves, and what moves cost.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// A resource as it is edited.
struct ResourceRow
{
   int index;
   std::string name;
   std::string label;
   std::optional<std::string> scope;
   std::optional<std::string> stat;
   std::optional<std::string> base_field;
   std::optional<std::string> max;
   std::optional<std::string> raises;
   std::optional<std::string> persist;
   std::string empty;
   json::Value regen;                       ///< A number or the name of a formula.
   int payers;                              ///< How many moves cost some of it.

   bool is_of_moves() const;
};

/// What a move costs of a resource.
struct CostRow
{
   std::string resource;
   std::optional<std::string> scope;
   json::Value amount;
   bool is_default;                         ///< Whether the move states no cost.
   bool is_fallback;                        ///< Whether it is the move for when no other can be used.
};

/// A resource to add.
struct NewResource
{
   std::string name;
   std::string scope;
   std::optional<std::string> label = {};
   std::optional<std::string> stat = {};
   std::optional<std::string> base_field = {};
   std::optional<int> at = {};
};

/// Where a move's own number of a resource is.
struct BaseRow
{
   std::string resource;
   std::string field;
   json::Value value;
};

namespace resources
{

inline constexpr const char* kKey = "resources";
inline constexpr const char* kBattler = "battler";
inline constexpr const char* kMove = "move";
inline constexpr const char* kFaint = "faint";
inline constexpr const char* kNoEmpty = "none";
inline constexpr const char* kCost = "cost";
inline constexpr const char* kStat = "stat";
inline constexpr const char* kBase = "base";
inline constexpr const char* kMax = "max";
inline constexpr const char* kRaises = "raises";
inline constexpr const char* kPersist = "persist";
inline constexpr const char* kEmpty = "empty";
inline constexpr const char* kRegen = "regen";
inline constexpr const char* kScope = "scope";
inline constexpr int64_t kLowestRegen = INT16_MIN;
inline constexpr int64_t kHighestRegen = INT16_MAX;

std::vector<std::string> names(const BattleProject& project, const std::optional<std::string>& scope = std::nullopt);

/// Throws DocumentError for an unknown resource, as all here do.
const json::Object& entry(const BattleProject& project, const std::string& name);

/// The roles of the record that hold a resource between battles.
std::vector<std::string> persist_roles(const BattleProject& project);

/// The resources that use a role, for people.
std::vector<std::string> of_role(const BattleProject& project, const std::string& role);
void rename_role(const BattleProject& project, const std::string& old, const std::string& name);

std::vector<ResourceRow> rows(const BattleProject& project);

/// How many resources of a scope some platforms hold. @param targets  none for the usual ones
int most(const std::string& scope, const std::vector<std::string>& targets = {});

/// Throws ManifestError when the resources don't compile.
void compile(const BattleProject& project);

/// The named formulas a resource can use, and the roles it can be kept in.
std::vector<std::string> formula_choices(const BattleProject& project);
std::vector<std::string> role_choices(const BattleProject& project, const std::optional<std::string>& scope,
                                      const std::optional<std::string>& current = std::nullopt);

/// @name Changes
/// They throw DocumentError and change nothing when the resources then wouldn't compile.
///@{
void add(const BattleProject& project, const NewResource& wanted);
void remove(const BattleProject& project, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);

/// @return how many places say the new name
int rename(const BattleProject& project, const std::string& old, const std::string& name);
void set_scope(const BattleProject& project, const std::string& name, const std::string& scope);

/// @param key    kLabel, kStat, kBase, kMax, kRaises, kPersist, kEmpty or kRegen
/// @param value  null for the usual one
void set(const BattleProject& project, const std::string& name, const std::string& key, json::Value value);
///@}

/// @name What moves cost
///@{
json::Object cost_of(const BattleProject& project, const json::Object& move);
std::optional<std::string> fallback_move(const BattleProject& project);
std::vector<CostRow> cost_rows(const BattleProject& project, const std::string& move);

/// @param amount  a number, the name of a formula, or null for the usual one
void set_cost(const BattleProject& project, const std::string& move, const std::string& resource, json::Value amount);
void reset_cost(const BattleProject& project, const std::string& move);
std::vector<BaseRow> base_rows(const BattleProject& project, const std::string& move);
///@}

/// How many formulas the resources and costs use.
int formula_count(const BattleProject& project);

/// The most of a resource any holder can have, or nothing while the battle doesn't compile.
std::optional<int64_t> highest(const BattleProject& project, const std::string& name);

} // namespace resources
} // namespace jasper::battle_edits
