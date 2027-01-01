/// @file
/// See growth_info.h.
#include "compilers/battles/growth_info.h"

#include <algorithm>

#include "compilers/rulesets/formula_math.h"

namespace jasper::battles
{

bool GrowthRule::holds(const Values& values) const
{
   return formula_math::evaluate(tree, values, scope->constants) != 0;
}

bool GrowthInfo::reads_fields() const
{
   bool trains = training && std::ranges::any_of(training->yields, [](int field) { return field != kNone8; });
   return trains || std::ranges::any_of(rules, [](const GrowthRule& rule)
   {
      return std::ranges::any_of(rule.tree.used_inputs(), [](const std::string& name)
      {
         return name.starts_with(kSpeciesPrefix);
      });
   });
}

int GrowthInfo::add(GrowthRule rule)
{
   rules.push_back(std::move(rule));
   return static_cast<int>(rules.size()) - 1;
}

} // namespace jasper::battles
