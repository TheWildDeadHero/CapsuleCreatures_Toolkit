/// @file
/// The fields a game gives its creatures besides the engine's own.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct FieldInfo
{
   std::string name;
   json::Value width;
   json::Value usual;
   bool is_usual_stated;
   std::vector<std::string> values;

   int64_t max() const;
};

struct FieldValue
{
   FieldInfo field;
   json::Value value;
   bool is_own;          ///< Whether the creature says it itself.
};

namespace species_fields
{

inline constexpr const char* kKey = "species_fields";
inline constexpr const char* kWidth = "width";
inline constexpr const char* kDefault = "default";
inline constexpr const char* kValues = "values";

/// The highest value of a width.
int64_t top_of(const json::Value& width);
std::vector<FieldInfo> all(const BattleProject& project);
std::vector<std::string> names(const BattleProject& project);

/// The creatures that state a field, and the rules and logic that read it.
std::vector<std::string> users(const BattleProject& project, const std::string& name);
std::vector<std::string> readers(const BattleProject& project, const std::string& name);
std::vector<FieldValue> values_of(const BattleProject& project, const std::string& species);

/// @name Changes
/// They throw DocumentError and change nothing when the fields then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name, int64_t width,
         std::optional<int64_t> usual = std::nullopt, std::optional<int> at = std::nullopt);

/// @return the creatures that lost a value
std::vector<std::string> remove(const BattleProject& project, const std::string& name);

/// @return how many places say the new name
int rename(const BattleProject& project, const std::string& old, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);
void set_width(const BattleProject& project, const std::string& name, int64_t width);
void set_default(const BattleProject& project, const std::string& name, const json::Value& value);

/// @param value  a number, the name of a value, or null for the usual one
void set_value(const BattleProject& project, const std::string& species, const std::string& name,
               const json::Value& value);
void set_values(const BattleProject& project, const std::string& name, const std::vector<std::string>& values);

/// Renames a value. @return how many places say the new name
int rename_value(const BattleProject& project, const std::string& name, const std::string& old,
                 const std::string& value);
///@}

} // namespace species_fields
} // namespace jasper::battle_edits
