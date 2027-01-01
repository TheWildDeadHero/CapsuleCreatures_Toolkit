/// @file
/// The formulas of a battle's ruleset.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::formulas
{

inline constexpr const char* kExpression = "expr";

/// The ruleset's formulas for stats.
std::vector<std::string> of_stats(const BattleProject& project);

/// The formulas with arguments that other formulas can call.
std::vector<std::string> named(const BattleProject& project);

/// A named formula's arguments; nothing for another one.
std::optional<std::vector<std::string>> arguments_of(const BattleProject& project, const std::string& name);

/// Every formula: the engine's places for them, the named ones and the stats'.
std::vector<std::string> all(const BattleProject& project);

/// What a formula reads.
std::vector<std::string> inputs_of(const BattleProject& project, const std::string& name);

/// A formula's entry; empty without one.
json::Object entry(const BattleProject& project, const std::string& name);

/// What to change of a formula.
struct Change
{
   std::optional<std::string> expression = {};
   std::optional<int64_t> low = {};
   std::optional<int64_t> high = {};
   std::optional<std::vector<std::string>> arguments = {};
};

/// Changes a formula, or adds one; throws DocumentError for a name or an argument the engine can't take.
void set(const BattleProject& project, const std::string& name, const Change& change);

/// What calls a formula.
std::vector<std::string> users(const BattleProject& project, const std::string& name);

/// Takes a named formula out; throws DocumentError while something calls it.
void remove(const BattleProject& project, const std::string& name);

} // namespace jasper::battle_edits::formulas
