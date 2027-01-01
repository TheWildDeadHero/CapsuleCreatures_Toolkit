/// @file
/// Runs the ruleset's formulas with values of one's own, whether or not the battle compiles.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper::battle_edits::formula_runs
{

/// The compiled formulas, or what is wrong with the ruleset.
struct Report
{
   std::vector<Formula> formulas = {};
   std::optional<std::string> problem = {};
};

Report report(const BattleProject& project);

/// The formula a problem is about, or nothing.
std::optional<std::string> named_in(const std::optional<std::string>& problem, std::vector<std::string> names);

/// A formula's inputs with the ranges the ruleset declares.
std::vector<std::pair<std::string, std::optional<Bounds>>> inputs_of(const BattleProject& project,
                                                                     const std::string& name);

/// What a formula gives; throws DocumentError.
int64_t run(const BattleProject& project, const std::string& name, const Values& values);

} // namespace jasper::battle_edits::formula_runs
