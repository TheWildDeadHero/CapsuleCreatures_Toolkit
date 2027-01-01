/// @file
/// Writes formulas as C++.
#pragma once

#include <map>
#include <string>

#include "compilers/rulesets/formula_node.h"

namespace jasper::formula_code
{

/// What a named formula's function starts with.
inline constexpr const char* kFormulaPrefix = "formula_";

/// A tree as a C++ expression.
/// @param names  C++ names of inputs and variables called otherwise
std::string of(const FormulaNode& node, const Constants& constants,
               const std::map<std::string, std::string>& names = {});

} // namespace jasper::formula_code
