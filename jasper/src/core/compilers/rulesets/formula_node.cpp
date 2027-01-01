/// @file
/// See formula_node.h.
#include "compilers/rulesets/formula_node.h"

#include <algorithm>

#include "text.h"

namespace jasper
{

Bounds Bounds::around(const std::vector<int64_t>& values)
{
   return {std::ranges::min(values), std::ranges::max(values)};
}

int64_t Bounds::clamp(int64_t value) const
{
   return std::max(low, std::min(high, value));
}

Bounds Bounds::clamp(const Bounds& other) const
{
   return {clamp(other.low), clamp(other.high)};
}

bool Bounds::holds(const Bounds& other) const
{
   return other.low >= low && other.high <= high;
}

std::string Bounds::text() const
{
   return message("[", low, ", ", high, "]");
}

std::set<std::string> FormulaNode::used_inputs() const
{
   std::set<std::string> used;

   if (kind == Kind::Variable)
   {
      used.insert(text);
   }

   for (const FormulaNode& part : parts)
   {
      used.merge(part.used_inputs());
   }

   return used;
}

} // namespace jasper
