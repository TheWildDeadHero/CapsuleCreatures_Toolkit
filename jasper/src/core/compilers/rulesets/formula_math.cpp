/// @file
/// See formula_math.h.
#include "compilers/rulesets/formula_math.h"

#include <algorithm>
#include <cmath>
#include <cstdlib>

#include "compilers/manifests.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper::formula_math
{

namespace
{

/// Functions, each with the number of values it takes.
using Arities = std::vector<std::pair<std::string, int>>;

using namespace ruleset_limits;
using manifests::refuse;

constexpr const char* kTypeInput = "type_exp";

int64_t apply(const std::string& op, int64_t a, int64_t b)
{
   if ((op == "<<" || op == ">>") && (b < 0 || b > kShiftMax))
   {
      refuse("shift amount ", b, " outside [0, ", kShiftMax, "]");
   }

   if (op == "%" && b == 0)
   {
      refuse("remainder by zero");
   }

   return op == "&"    ? a & b
          : op == "|"  ? a | b
          : op == "^"  ? a ^ b
          : op == "<<" ? a * (int64_t{1} << b)
          : op == ">>" ? a >> b
          : op == "+"  ? a + b
          : op == "-"  ? a - b
          : op == "*"  ? a * b
          : op == "/"  ? divide(a, b)
          : op == "%"  ? a % b
          : op == "<"  ? a < b
          : op == "<=" ? a <= b
          : op == ">"  ? a > b
          : op == ">=" ? a >= b
          : op == "==" ? a == b
                       : a != b;
}

int64_t type_scale(const PipelineScope& scope, const Values& values, int64_t value)
{
   const std::string& combine = scope.battle.chart.combine;
   auto exponent = values.find(kTypeInput);

   if (exponent == values.end())
   {
      return value;
   }

   if (combine == "exponent")
   {
      return pow2(value, exponent->second);
   }

   if (!scope.types)
   {
      refuse("type_scale() with combine '", combine, "' needs the target's tiers (run_pipeline types=)");
   }

   if (combine == "sequential")
   {
      for (int64_t factor : *scope.types)
      {
         value = value * factor >> kQ8Shift;
      }

      return value;
   }

   int64_t joined = kQ8One;

   for (int64_t factor : *scope.types)
   {
      joined = std::min(kU16Max, joined * factor >> kQ8Shift);
   }

   return value * joined >> kQ8Shift;
}

int64_t run_function(const std::string& name, const std::vector<int64_t>& v, const Values& values,
                     const Constants& constants, const PipelineScope* scope)
{
   constexpr size_t kThird = 2;

   if (name == "min")
   {
      return std::min(v[0], v[1]);
   }

   if (name == "max")
   {
      return std::max(v[0], v[1]);
   }

   if (name == "clamp")
   {
      return Bounds{v[1], v[kThird]}.clamp(v[0]);
   }

   if (name == "abs")
   {
      return std::abs(v[0]);
   }

   if (name == "isqrt")
   {
      return isqrt(v[0]);
   }

   if (name == "isqrt_ceil")
   {
      return isqrt_ceil(v[0]);
   }

   if (name == "stage_scale")
   {
      return stage_value(*scope, v[0], v[1], v[kThird]);
   }

   if (name == "staged" || name == "accuracy_staged")
   {
      return stage_value(*scope, static_cast<int64_t>(stage_for(scope->battle, name)), v[0], v[1]);
   }

   if (name == "crit_chance")
   {
      return crit_odds(scope->battle, v[0], name).number;
   }

   if (name == "crit_out_of")
   {
      return crit_odds(scope->battle, v[0], name).of;
   }

   if (name == "type_scale")
   {
      return type_scale(*scope, values, v[0]);
   }

   if (name == "mulq8")
   {
      return v[0] * v[1] >> kQ8Shift;
   }

   if (name == "pow2")
   {
      return pow2(v[0], v[1]);
   }

   return scope->formulas.at(name).run(v, &constants);
}

} // namespace

const std::vector<std::pair<std::string, int>>& helpers()
{
   static const Arities kHelpers = {
      {"staged", 2}, {"accuracy_staged", 2}, {"stage_scale", 3}, {"crit_chance", 1},
      {"crit_out_of", 1}, {"mulq8", 2}, {"pow2", 2}, {"type_scale", 1}};
   return kHelpers;
}

bool is_helper(std::string_view name)
{
   return std::ranges::any_of(helpers(), [&](const auto& helper) { return helper.first == name; });
}

int64_t divide(int64_t a, int64_t b)
{
   if (b == 0)
   {
      refuse("division by zero");
   }

   return a / b;
}

int64_t isqrt(int64_t value)
{
   if (value < 0)
   {
      refuse("isqrt of a negative value");
   }

   auto root = static_cast<int64_t>(std::sqrt(static_cast<double>(value)));

   while (root * root > value)
   {
      root--;
   }

   while ((root + 1) * (root + 1) <= value)
   {
      root++;
   }

   return root;
}

int64_t isqrt_ceil(int64_t value)
{
   int64_t root = isqrt(value);
   return root * root == value ? root : root + 1;
}

int64_t pow2(int64_t value, int64_t exponent)
{
   return exponent >= 0 ? value * (int64_t{1} << std::min<int64_t>(exponent, kPow2MaxUp))
                        : value >> std::min<int64_t>(-exponent, kPow2MaxDown);
}

int64_t apply_ratio(int64_t value, const Ratio& ratio)
{
   return ratio.of != 0 ? value * ratio.number / ratio.of : value;
}

size_t stage_for(const PipelineBattle& battle, std::string_view function)
{
   bool is_staged = function == "staged";
   bool is_accuracy = function == "accuracy_staged";
   std::optional<size_t> index = is_staged ? battle.stat_stage : is_accuracy ? battle.accuracy_stage
                                                                             : battle.crit_stage;

   if (!index)
   {
      refuse(function, "() scales by ",
             is_staged     ? "the table every stat stage shares, but the stat stages' tables differ or there are none "
                             "(stage_scale(offense_stage_id, v, stage) names the stat's own stage)"
             : is_accuracy ? "the accuracy stage, but the battle has none (a stage of kind accuracy)"
                           : "the crit stage's odds, but the battle has no crit stage with an odds table");
   }

   return *index;
}

int64_t stage_value(const PipelineScope& scope, int64_t index, int64_t value, int64_t stage)
{
   if (index < 0 || index >= static_cast<int64_t>(scope.battle.stages.size()))
   {
      return value;
   }

   const StageScale& scale = scope.battle.stages[static_cast<size_t>(index)];
   int64_t at = scale.range.clamp(stage);

   if (scale.table)
   {
      return apply_ratio(value, scale.table->at(static_cast<size_t>(at - scale.range.low)));
   }

   return scale.formula ? scope.formulas.at(*scale.formula).run(std::vector<int64_t>{value, at}) : value;
}

Ratio crit_odds(const PipelineBattle& battle, int64_t stage, std::string_view function)
{
   const StageScale& scale = battle.stages[stage_for(battle, function)];
   return scale.odds->at(static_cast<size_t>(scale.range.clamp(stage) - scale.range.low));
}

int64_t evaluate(const FormulaNode& node, const Values& values, const Constants& constants,
                 const PipelineScope* scope)
{
   auto value_of = [&](size_t part) { return evaluate(node.parts[part], values, constants, scope); };

   switch (node.kind)
   {
   case FormulaNode::Kind::Number:
      return node.value;

   case FormulaNode::Kind::Variable:
      return values.at(node.text);

   case FormulaNode::Kind::Constant:
      return constants.at(node.text);

   case FormulaNode::Kind::Unary:
   {
      int64_t given = value_of(0);
      return node.text == "-" ? -given : node.text == "!" ? given == 0 : ~given;
   }

   case FormulaNode::Kind::Binary:
      if (node.text == "&&")
      {
         return value_of(0) != 0 && value_of(1) != 0;
      }

      if (node.text == "||")
      {
         return value_of(0) != 0 || value_of(1) != 0;
      }

      {
         int64_t left = value_of(0);
         return apply(node.text, left, value_of(1));
      }

   default:
      break;
   }

   if (node.text == "if")
   {
      constexpr size_t kThen = 1;
      return value_of(value_of(0) != 0 ? kThen : kThen + 1);
   }

   std::vector<int64_t> arguments;

   for (size_t i = 0; i < node.parts.size(); i++)
   {
      arguments.push_back(value_of(i));
   }

   return run_function(node.text, arguments, values, constants, scope);
}

} // namespace jasper::formula_math
