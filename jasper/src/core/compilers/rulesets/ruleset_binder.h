/// @file
/// Checks a ruleset's pipelines against a battle's numbers, and runs them.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "compilers/rulesets/ruleset.h"

namespace jasper
{

/// A step a pipeline ran.
struct TracedStep
{
   size_t index;
   StepKind kind;
   std::string variable;    ///< The variable it set.
   int64_t value;           ///< The variable's value after it.
};

/// What a pipeline computed.
struct PipelineRun
{
   Values outputs;
   Values variables;        ///< Every input and variable.
   std::vector<TracedStep> trace;
};

namespace ruleset_binder
{

/// What a run leaves to its caller; what is empty changes nothing.
struct Surroundings
{
   /// A point's new value from its name and the old one, or nothing for no change.
   std::function<std::optional<int64_t>(const std::string& name, int64_t value)> point = {};

   /// Draws below a number; without it draws are 0.
   std::function<int64_t(int64_t span)> roll = {};

   /// The multipliers of the target's types.
   std::optional<std::vector<int64_t>> types = {};
};

/// Checks the ruleset for a battle; throws ManifestError.
/// @param battle  the battle's numbers, or nothing for neutral ones
/// @param where   the ruleset's name, for messages
BoundRuleset bind(const Ruleset& ruleset, const std::optional<PipelineBattle>& battle, const std::string& where);

/// Runs a pipeline.
PipelineRun run(const BoundRuleset& ruleset, const std::string& name, const Values& inputs,
                const Surroundings& with = {});

/// A draw that gives the same number each time, held below the span.
std::function<int64_t(int64_t span)> fixed_roll(int64_t value);

} // namespace ruleset_binder

} // namespace jasper
