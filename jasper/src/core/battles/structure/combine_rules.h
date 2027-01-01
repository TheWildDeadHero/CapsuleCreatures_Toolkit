/// @file
/// The rules that give a combination's result, and their tables.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::combine_rules
{

inline constexpr const char* kTable = "table";
inline constexpr const char* kSymmetric = "symmetric";
inline constexpr const char* kChance = "chance";
inline constexpr const char* kWeight = "weight";
inline constexpr const char* kExpression = "expression";
inline constexpr const char* kOutOf = "out_of";
inline constexpr const char* kWhere = "where";
inline constexpr const char* kChoose = "choose";
inline constexpr const char* kElse = "else";

/// A cell of a table: two values of its key, and the result.
struct Cell
{
   json::Value row;
   json::Value column;
   json::Value result;
};

/// How a rule can pick among creatures. @param offers  whether the method offers its results
std::vector<std::string> pick_choices(bool offers);

/// @name Tables; changes throw DocumentError
///@{
/// A table of a method; throws DocumentError without it.
const json::Object& table_of(const json::Object& method, const std::string& table);
std::vector<Cell> cells(const json::Object& table);

/// The values a key of a table can have.
std::vector<std::string> key_values(const BattleProject& project, const std::string& key);
void add_table(const BattleProject& project, const std::string& method, const std::string& table,
               const std::string& key);
void remove_table(const BattleProject& project, const std::string& method, const std::string& table);
void rename_table(const BattleProject& project, const std::string& method, const std::string& old,
                  const std::string& name);

/// What to change of a table; what is left out stays.
struct TableChange
{
   std::optional<std::string> key = {};
   std::optional<bool> is_symmetric = {};
   std::optional<std::pair<int64_t, int64_t>> inputs = {};   ///< The places of the two creatures it looks at.
};

void set_table(const BattleProject& project, const std::string& method, const std::string& table,
               const TableChange& change);

/// @param cell  a null result takes the cell away
void set_cell(const BattleProject& project, const std::string& method, const std::string& table, const Cell& cell);
///@}

/// @name Rules, by their places; changes throw DocumentError
///@{
/// What gives a rule's result: recipe, table or expression.
std::string kind_of(const json::Object& rule);
void add(const BattleProject& project, const std::string& method, const json::Object& rule,
         std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& method, int index);
void move(const BattleProject& project, const std::string& method, int index, int by);

/// Sets parts of a rule; null or an empty text takes one away.
void set(const BattleProject& project, const std::string& method, int index,
         const std::vector<std::pair<std::string, json::Value>>& parts);
void set_chance(const BattleProject& project, const std::string& method, int index, const std::string& value,
                std::optional<int64_t> out_of = std::nullopt);
void set_weight(const BattleProject& project, const std::string& method, int index, const std::string& value);
///@}

/// @name A rule's parts as text, and back
///@{
json::Value weight_of(const std::string& text);
std::string chance_text(const json::Object& rule);
json::Array read_recipe(const std::string& text);
std::string recipe_text(const json::Object& rule);
std::string describe(const json::Object& rule);
json::Object pick_of(const json::Object& rule);
///@}

/// Takes an empty list or object away.
void drop_empty(json::Object& holder, const std::string& key);

} // namespace jasper::battle_edits::combine_rules
