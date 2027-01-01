/// @file
/// A checked ruleset: formulas, points and pipelines.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "compilers/rulesets/pipeline_battle.h"
#include "json/value.h"
#include "ordered_map.h"

namespace jasper
{

/// A checked formula.
struct Formula
{
   std::string name;
   std::vector<std::string> inputs;
   FormulaNode tree;
   std::string expr;
   Bounds range;           ///< What its value is held to.
   Bounds bounds;          ///< What its value can reach before that.
   Ranges ranges;          ///< The inputs' declared ranges.
   Constants constants;    ///< The ruleset's constants.

   /// Whether the declared range cuts values off.
   bool clamp_active() const;

   /// The formula's value.
   /// @param values  a value per input, in their order
   /// @param with    other constants than the ruleset's, or null
   int64_t run(const std::vector<int64_t>& values, const Constants* with = nullptr) const;
   int64_t run(const Values& values, const Constants* with = nullptr) const;
};

/// A point: a place in a pipeline where the owners of effect logic may change a value.
struct RulePoint
{
   int id;
   std::string holder;                  ///< Whose handlers run: "user", "target" or "self".
   std::vector<std::string> sources;    ///< Which owners' handlers run, in order.
   json::Array range_spec;              ///< The value's range as the ruleset states it (numbers or constants).
   Bounds range = {};                   ///< The same, known once a battle is bound.
};

/// What a step of a pipeline does.
enum class StepKind
{
   Let,     ///< Computes a variable.
   Point,   ///< Lets handlers change a variable.
   Roll,    ///< Draws a random number.
};

/// A step of a pipeline.
struct PipelineStep
{
   StepKind kind;
   std::string variable;                      ///< The variable it sets.
   std::string point = {};                    ///< The point's name.
   std::string expr = {};                     ///< The text of its expression (not of a point).
   std::optional<FormulaNode> tree = {};      ///< The expression (not of a point).
   std::optional<json::Array> range_spec = {};   ///< What the variable is held to, as the ruleset states it.

   /// @name Known once a battle is bound
   ///@{
   std::optional<Bounds> range = {};          ///< range_spec as numbers.
   Bounds analysed = {};                      ///< The range the expression reaches.
   Bounds bounds = {};                        ///< The range of the variable after the step.
   ///@}

   /// Whether its declared range cuts values off.
   bool clamp_active() const;
};

/// A pipeline: the steps that compute damage, speed, odds and the like.
struct Pipeline
{
   std::vector<PipelineStep> steps;
   std::vector<std::string> inputs;     ///< What the engine passes in.
   std::vector<std::string> outputs;    ///< The variables the engine reads.
   Ranges ranges = {};                  ///< The variables' ranges after the last step, once a battle is bound.
};

/// A checked ruleset.
struct Ruleset
{
   Constants constants;
   Ranges inputs;
   OrderedMap<Formula> formulas;        ///< The engine's formulas, then the named ones.
   OrderedMap<Formula> stat_formulas;
   OrderedMap<RulePoint> points;
   OrderedMap<Pipeline> pipelines;

   /// The formulas the ruleset names itself.
   OrderedMap<Formula> named_formulas() const;

   /// A formula of any kind.
   const Formula& formula_of(const std::string& name) const;
};

/// A ruleset checked against a battle's numbers.
struct BoundRuleset : Ruleset
{
   PipelineBattle battle;
   Constants pipeline_constants;        ///< The constants with those of the battle.
   OrderedMap<Formula> named;           ///< The named formulas, which the helpers call.

   /// What the pipelines' helpers read; good while this ruleset stays where it is.
   PipelineScope scope() const;
};

} // namespace jasper
