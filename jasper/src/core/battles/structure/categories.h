/// @file
/// The categories of a battle's moves and hits, and whether a move's type gives its category.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "compilers/battles/stat_compiler.h"

namespace jasper::battle_edits
{

/// A category as it is edited.
struct CategoryRow
{
   int index;
   std::string name;
   std::optional<std::string> offense;
   std::optional<std::string> defense;
   bool is_damaging;
   int moves;                           ///< How many moves have it.
   bool is_self_hit;
   std::vector<std::string> types;      ///< The types whose moves it is for.
};

/// The category a type gives.
struct TypeCategoryRow
{
   std::string type;
   std::optional<std::string> category;
   int moves;                           ///< How many damaging moves the type has.
};

/// The stats a damaging category uses; neither for one that does no damage.
struct CategoryStats
{
   std::optional<std::string> offense = {};
   std::optional<std::string> defense = {};
};

namespace categories
{

inline constexpr const char* kKey = "categories";
inline constexpr const char* kTypeKey = battles::stat_compiler::kCategoryByTypeKey;
inline constexpr const char* kHitKey = battles::stat_compiler::kHitCategoryKey;
inline constexpr const char* kOffense = "offense";
inline constexpr const char* kDefense = "defense";
inline constexpr const char* kCategory = "category";
inline constexpr int kMost = 4;

/// @name What gives a move its category
///@{
inline constexpr const char* kByMove = "move";
inline constexpr const char* kByType = "type";
const std::vector<std::string>& modes();
std::string mode(const BattleProject& project);
///@}

std::vector<std::string> names(const BattleProject& project);

/// The tables of types, or null without them.
const json::Object* by_type(const BattleProject& project);
const json::Object* hit_table(const BattleProject& project);

/// The categories that do damage. Throws DocumentError when the categories don't compile.
std::vector<std::string> damaging(const BattleProject& project);

/// The category of a move.
std::optional<std::string> of(const BattleProject& project, const json::Object& move);
std::vector<CategoryRow> rows(const BattleProject& project);
std::vector<TypeCategoryRow> type_rows(const BattleProject& project);
std::vector<TypeCategoryRow> hit_rows(const BattleProject& project);

/// @name Changes; they throw DocumentError
///@{
/// Lets the moves or their types give the category. @param usual  the one for types without damaging moves
/// @return how many moves have another category now
int set_mode(const BattleProject& project, const std::string& wanted,
             const std::optional<std::string>& usual = std::nullopt);
int set_type(const BattleProject& project, const std::string& type, const std::string& category);

/// Gives a new type a category in the tables.
void type_added(const BattleProject& project, const std::string& type);
void set_hit(const BattleProject& project, bool on, const std::optional<std::string>& usual = std::nullopt);
void set_hit_type(const BattleProject& project, const std::string& type, const std::string& category);
void add(const BattleProject& project, const std::string& name, const CategoryStats& stats = {},
         std::optional<int> at = std::nullopt);
void set_damage(const BattleProject& project, const std::string& name, const CategoryStats& stats);
void remove(const BattleProject& project, const std::string& name);

/// Names the category that was the first in the moves that took it without saying so.
void keep_default(const BattleProject& project, const std::optional<std::string>& first);
///@}

} // namespace categories
} // namespace jasper::battle_edits
