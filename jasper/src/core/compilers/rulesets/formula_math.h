/// @file
/// Computes formulas as the engine does.
#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "compilers/rulesets/pipeline_battle.h"

namespace jasper::formula_math
{

/// The pipelines' helper functions, with their number of arguments.
const std::vector<std::pair<std::string, int>>& helpers();
bool is_helper(std::string_view name);

/// A division that rounds toward zero, refusing a zero divisor.
int64_t divide(int64_t a, int64_t b);

/// The largest whole number whose square is not above a value.
int64_t isqrt(int64_t value);

/// The smallest whole number whose square is not below a value.
int64_t isqrt_ceil(int64_t value);

/// A value times a power of two, held to what the engine shifts by.
int64_t pow2(int64_t value, int64_t exponent);

/// A value times a fraction, rounded toward zero.
int64_t apply_ratio(int64_t value, const Ratio& ratio);

/// The index of the stage a helper reads; throws ManifestError when the battle has none.
size_t stage_for(const PipelineBattle& battle, std::string_view function);

/// A value scaled by a stage; an index no stage has leaves it alone.
int64_t stage_value(const PipelineScope& scope, int64_t index, int64_t value, int64_t stage);

/// The odds of a critical hit stage.
Ratio crit_odds(const PipelineBattle& battle, int64_t stage, std::string_view function);

/// The value of a tree.
/// @param values  the inputs' and variables' values
/// @param scope   what the helpers read, or null outside pipelines
int64_t evaluate(const FormulaNode& node, const Values& values, const Constants& constants,
                 const PipelineScope* scope = nullptr);

} // namespace jasper::formula_math
