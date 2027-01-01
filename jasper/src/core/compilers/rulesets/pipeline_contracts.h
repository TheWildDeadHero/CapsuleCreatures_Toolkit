/// @file
/// The engine's formulas and pipelines: what it passes to each and reads from it.
#pragma once

#include <map>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "compilers/rulesets/pipeline_battle.h"
#include "json/value.h"

namespace jasper
{

struct PipelineContract
{
   std::string name;
   std::string struct_name;                                  ///< The engine's structure with the inputs.
   std::vector<std::string> inputs;
   std::vector<std::pair<std::string, Bounds>> outputs;      ///< With the ranges the engine takes.
   bool has_points = true;                                   ///< Whether it may have points (one outside battle can't).
};

namespace pipeline_contracts
{

/// The point that may change a move's type.
inline constexpr const char* kMoveTypePoint = "move_type";

/// The range of a point's value where nothing else is said.
inline constexpr Bounds kPointValueRange = {0, ruleset_limits::kU16Max};

/// Handlers of these sources belong to a point's holder.
const std::vector<std::string>& holder_sources();

/// Whose handlers a point can run.
const std::vector<std::string>& holders();

/// Every source of handlers, in the engine's order.
const std::vector<std::string>& point_sources();

/// The formulas the engine calls, with their inputs.
const std::vector<std::pair<std::string, std::vector<std::string>>>& formula_slots();

/// The inputs of a formula the engine calls, or null.
const std::vector<std::string>* slot_inputs(std::string_view name);

/// The inputs of every stat formula.
const std::vector<std::string>& stat_inputs();

/// Inputs a caller may leave out, with the value they have then.
const Values& input_defaults();

/// The pipelines.
const std::vector<PipelineContract>& pipelines();

/// A pipeline's contract, or null.
const PipelineContract* find(std::string_view name);

/// The steps a pipeline has when the ruleset leaves it out.
const json::Object& optional_pipelines();

/// The ranges of every pipeline's inputs in a battle.
std::map<std::string, Ranges> input_ranges(const PipelineBattle& battle);

} // namespace pipeline_contracts

} // namespace jasper
