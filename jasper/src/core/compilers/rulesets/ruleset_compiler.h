/// @file
/// Checks rulesets (capsule.ruleset/2): formulas, points and pipelines.
#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

#include "compilers/rulesets/ruleset.h"
#include "json/value.h"

namespace jasper::ruleset_compiler
{

inline constexpr const char* kSchema = "capsule.ruleset/2";

/// Constants that come from the battle's rules, with a stand-in value until a battle is bound.
const std::vector<std::string>& battle_constants();

/// Whether a text can name a formula, a stat formula, a point or a variable.
bool is_rule_name(std::string_view name);

/// Checks a ruleset; throws ManifestError.
/// @param given  the manifest without editor data
/// @param where  its name, for messages
Ruleset load(const json::Value& given, const std::string& where);

/// A range given as [lowest, highest], each a number or a constant's name.
/// @param is_ordered  whether the ends are known already and must be in order
Bounds check_range(const json::Value& given, const Constants& constants, const std::string& where,
                   bool is_ordered = true);

/// The experience each level needs, from a formula in n; it never falls.
/// @param levels  the highest level
/// @param most    the most experience a creature can have
std::vector<int64_t> growth_table(const json::Value& text, const Constants& constants, int64_t levels,
                                  const std::string& where, int64_t most = INT32_MAX);

} // namespace jasper::ruleset_compiler
