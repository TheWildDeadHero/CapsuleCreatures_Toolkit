/// @file
/// Finds the lowest and highest value a formula can reach, and refuses one that can leave 32 bits.
#pragma once

#include <string>

#include "compilers/rulesets/formula_node.h"
#include "compilers/rulesets/pipeline_battle.h"

namespace jasper
{

/// The range of a formula's value; throws ManifestError.
/// @param ranges  the ranges of the inputs and variables
/// @param where   where the formula stands, for messages
/// @param scope   what the helpers read, or null outside pipelines
Bounds bounds_of(const FormulaNode& node, const Ranges& ranges, const Constants& constants, const std::string& where,
                 const PipelineScope* scope = nullptr);

} // namespace jasper
