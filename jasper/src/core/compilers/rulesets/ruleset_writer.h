/// @file
/// Writes a ruleset's formulas and pipelines as C++.
#pragma once

#include <string>
#include <vector>

#include "compilers/rulesets/ruleset.h"

namespace jasper::ruleset_writer
{

/// A name in capitals and small letters: "same_type" is "SameType".
std::string camel(const std::string& name);

/// The functions of the formulas.
/// @param stat_formulas  the stat formulas the battle uses
std::vector<std::string> functions(const Ruleset& ruleset, const std::vector<std::string>& stat_formulas);

/// The function that computes a stat by its index.
std::vector<std::string> stat_dispatch(const std::vector<std::string>& stat_formulas);

/// The functions of the pipelines.
std::vector<std::string> pipelines(const BoundRuleset& ruleset);

} // namespace jasper::ruleset_writer
