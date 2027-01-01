/// @file
/// See ruleset_binder.h.
#include "compilers/rulesets/ruleset_binder.h"

#include <algorithm>

#include "compilers/manifests.h"
#include "compilers/rulesets/formula_bounds.h"
#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "compilers/rulesets/ruleset_compiler.h"

namespace jasper::ruleset_binder
{

namespace
{

using manifests::refuse;

PipelineBattle neutral_battle(const Ruleset& ruleset)
{
   PipelineBattle battle;

   if (auto level = ruleset.inputs.find("level"); level != ruleset.inputs.end())
   {
      battle.level_max = Bounds{1, ruleset_limits::kByteMax}.clamp(level->second.high);
   }

   if (!ruleset.stat_formulas.empty())
   {
      int64_t highest = INT64_MIN;

      for (const auto& [name, formula] : ruleset.stat_formulas)
      {
         highest = std::max(highest, formula.range.high);
      }

      battle.stat_cap = Bounds{1, ruleset_limits::kU16Max}.clamp(highest);
   }

   return battle;
}

/// Fills in what a step reaches with the ranges before it.
void bind_step(PipelineStep& step, const Ranges& ranges, const BoundRuleset& ruleset, const std::string& where)
{
   if (step.kind == StepKind::Point)
   {
      const Bounds& given = ruleset.points.at(step.point).range;
      const Bounds& have = ranges.at(step.variable);
      step.bounds = {std::min(have.low, given.low), std::max(have.high, given.high)};
      return;
   }

   PipelineScope scope = ruleset.scope();
   Bounds found = bounds_of(*step.tree, ranges, ruleset.pipeline_constants, where, &scope);

   if (step.kind == StepKind::Roll)
   {
      if (found.high > ruleset_limits::kDrawSpan)
      {
         refuse(where, ": span can reach ", found.high, " (at most ", ruleset_limits::kDrawSpan, ")");
      }

      step.bounds = {0, std::max<int64_t>(0, found.high - 1)};
      return;
   }

   step.analysed = found;

   if (step.range_spec)
   {
      step.range = ruleset_compiler::check_range(*step.range_spec, ruleset.pipeline_constants, where + ".range");
   }

   step.bounds = step.range ? step.range->clamp(found) : found;
}

Pipeline bind_pipeline(const std::string& name, Pipeline pipeline, Ranges ranges, const BoundRuleset& ruleset,
                       const std::string& where)
{
   for (size_t i = 0; i < pipeline.steps.size(); i++)
   {
      PipelineStep& step = pipeline.steps[i];
      bind_step(step, ranges, ruleset, message(where, "[", i, "]"));
      ranges[step.variable] = step.bounds;
   }

   for (const auto& [output, taken] : pipeline_contracts::find(name)->outputs)
   {
      if (!taken.holds(ranges.at(output)))
      {
         refuse(where, ": output ", output, " can reach ", ranges.at(output).text(), "; the engine needs ",
                taken.text());
      }
   }

   pipeline.ranges = std::move(ranges);
   return pipeline;
}

} // namespace

BoundRuleset bind(const Ruleset& ruleset, const std::optional<PipelineBattle>& battle, const std::string& where)
{
   BoundRuleset bound;
   static_cast<Ruleset&>(bound) = ruleset;
   bound.battle = battle ? *battle : neutral_battle(ruleset);
   bound.pipeline_constants = ruleset.constants;
   bound.pipeline_constants["STAT_CAP"] = bound.battle.stat_cap;
   bound.pipeline_constants["LEVEL_MAX"] = bound.battle.level_max;
   bound.named = ruleset.named_formulas();
   bound.points = {};
   bound.pipelines = {};

   for (const auto& [name, given] : ruleset.points)
   {
      RulePoint point = given;
      point.range = ruleset_compiler::check_range(point.range_spec, bound.pipeline_constants,
                                                  message(where, ": points.", name, ".range"));
      bound.points.add(name, std::move(point));
   }

   std::map<std::string, Ranges> inputs = pipeline_contracts::input_ranges(bound.battle);

   for (const auto& [name, pipeline] : ruleset.pipelines)
   {
      bound.pipelines.add(name, bind_pipeline(name, pipeline, inputs.at(name), bound,
                                              message(where, ": pipelines.", name)));
   }

   return bound;
}

PipelineRun run(const BoundRuleset& ruleset, const std::string& name, const Values& inputs, const Surroundings& with)
{
   const Pipeline& pipeline = ruleset.pipelines.at(name);
   PipelineScope scope = {ruleset.named, ruleset.battle, with.types};
   PipelineRun made;
   Values& values = made.variables;

   for (const std::string& input : pipeline.inputs)
   {
      auto given = inputs.find(input);
      values[input] = given != inputs.end() ? given->second : pipeline_contracts::input_defaults().at(input);
   }

   for (size_t i = 0; i < pipeline.steps.size(); i++)
   {
      const PipelineStep& step = pipeline.steps[i];

      if (step.kind == StepKind::Point)
      {
         std::optional<int64_t> changed = with.point ? with.point(step.point, values[step.variable]) : std::nullopt;

         if (changed)
         {
            values[step.variable] = ruleset.points.at(step.point).range.clamp(*changed);
         }
      }
      else
      {
         int64_t value = formula_math::evaluate(*step.tree, values, ruleset.pipeline_constants, &scope);

         if (step.kind == StepKind::Roll)
         {
            value = value > 0 && with.roll ? with.roll(value) : 0;
         }
         else if (step.range)
         {
            value = step.range->clamp(value);
         }

         values[step.variable] = value;
      }

      made.trace.push_back({i, step.kind, step.variable, values[step.variable]});
   }

   for (const std::string& output : pipeline.outputs)
   {
      made.outputs[output] = values[output];
   }

   return made;
}

std::function<int64_t(int64_t span)> fixed_roll(int64_t value)
{
   return [value](int64_t span) { return std::max<int64_t>(0, std::min(span - 1, value)); };
}

} // namespace jasper::ruleset_binder
