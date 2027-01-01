/// @file
/// See ruleset.h.
#include "compilers/rulesets/ruleset.h"

#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/pipeline_contracts.h"

namespace jasper
{

bool Formula::clamp_active() const
{
   return !range.holds(bounds);
}

int64_t Formula::run(const std::vector<int64_t>& values, const Constants* with) const
{
   Values named;

   for (size_t i = 0; i < inputs.size() && i < values.size(); i++)
   {
      named[inputs[i]] = values[i];
   }

   return run(named, with);
}

int64_t Formula::run(const Values& values, const Constants* with) const
{
   return range.clamp(formula_math::evaluate(tree, values, with != nullptr ? *with : constants));
}

bool PipelineStep::clamp_active() const
{
   return range && !range->holds(analysed);
}

OrderedMap<Formula> Ruleset::named_formulas() const
{
   OrderedMap<Formula> named;

   for (const auto& [name, formula] : formulas)
   {
      if (pipeline_contracts::slot_inputs(name) == nullptr)
      {
         named.add(name, formula);
      }
   }

   return named;
}

const Formula& Ruleset::formula_of(const std::string& name) const
{
   const Formula* found = formulas.find(name);
   return found != nullptr ? *found : stat_formulas.at(name);
}

PipelineScope BoundRuleset::scope() const
{
   return {named, battle};
}

} // namespace jasper
