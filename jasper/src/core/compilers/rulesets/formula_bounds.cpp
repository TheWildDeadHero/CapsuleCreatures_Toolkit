/// @file
/// See formula_bounds.h.
#include "compilers/rulesets/formula_bounds.h"

#include <algorithm>
#include <bit>
#include <cstdlib>
#include <functional>

#include "compilers/manifests.h"
#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper
{

namespace
{

using namespace ruleset_limits;
using manifests::refuse;

int bit_length(int64_t value)
{
   return std::bit_width(static_cast<uint64_t>(value));
}

Bounds corners(const Bounds& a, const Bounds& b, const std::function<int64_t(int64_t, int64_t)>& compute)
{
   return Bounds::around({compute(a.low, b.low), compute(a.low, b.high), compute(a.high, b.low),
                          compute(a.high, b.high)});
}

Bounds remainder_range(const Bounds& a, const Bounds& b)
{
   int64_t most = std::max(std::abs(b.low), std::abs(b.high)) - 1;
   return {a.low >= 0 ? 0 : -std::min(most, std::abs(a.low)), a.high <= 0 ? 0 : std::min(most, a.high)};
}

Bounds bits(const std::string& op, const Bounds& a, const Bounds& b)
{
   if (a.low >= 0 && b.low >= 0)
   {
      int64_t top = (int64_t{1} << bit_length(std::max(a.high, b.high))) - 1;
      return op == "&"   ? Bounds{0, std::min(a.high, b.high)}
             : op == "|" ? Bounds{std::max(a.low, b.low), top}
                         : Bounds{0, top};
   }

   if (op == "&" && (a.low >= 0 || b.low >= 0))
   {
      return {0, a.low >= 0 ? a.high : b.high};
   }

   int size = 0;

   for (int64_t value : {a.low, a.high, b.low, b.high})
   {
      size = std::max(size, bit_length(value >= 0 ? value : ~value));
   }

   return {-(int64_t{1} << size), (int64_t{1} << size) - 1};
}

/// The smallest range that holds some ranges.
Bounds joined(const std::vector<Bounds>& ranges)
{
   return {std::ranges::min(ranges, {}, &Bounds::low).low, std::ranges::max(ranges, {}, &Bounds::high).high};
}

class Analysis
{
public:
   Analysis(const Ranges& ranges, const Constants& constants, const std::string& where, const PipelineScope* scope) :
      ranges_(ranges), constants_(constants), where_(where), scope_(scope)
   {
   }

   Bounds of(const FormulaNode& node) const
   {
      switch (node.kind)
      {
      case FormulaNode::Kind::Number:
         if (node.value > INT32_MAX)
         {
            refuse(where_, ": ", node.text, " can reach [", node.text, ", ", node.text, "], outside int32");
         }

         return {node.value, node.value};

      case FormulaNode::Kind::Variable:
         return ranges_.at(node.text);

      case FormulaNode::Kind::Constant:
      {
         int64_t value = constants_.at(node.text);
         return check({value, value}, node.text);
      }

      case FormulaNode::Kind::Unary:
      {
         Bounds given = of(node.parts.front());
         return node.text == "-"   ? check({-given.high, -given.low}, "negation")
                : node.text == "!" ? kBoolRange
                                   : check({~given.high, ~given.low}, "bitwise not");
      }

      case FormulaNode::Kind::Binary:
      {
         Bounds left = of(node.parts.front());
         return operation(node.text, left, of(node.parts.back()));
      }

      default:
         break;
      }

      std::vector<Bounds> given;
      std::ranges::transform(node.parts, std::back_inserter(given), [this](const FormulaNode& part)
      {
         return of(part);
      });
      return call(node.text, given);
   }

private:
   Bounds check(const Bounds& found, const std::string& what) const
   {
      if (!kInt32Range.holds(found))
      {
         refuse(where_, ": ", what, " can reach ", found.text(), ", outside int32");
      }

      return found;
   }

   Bounds operation(const std::string& op, const Bounds& a, const Bounds& b) const
   {
      if (op == "&" || op == "|" || op == "^")
      {
         return check(bits(op, a, b), "bitwise " + op);
      }

      if (op == "<<" || op == ">>")
      {
         return check(shift(op, a, b), "shift");
      }

      if (op == "+")
      {
         return check({a.low + b.low, a.high + b.high}, "sum");
      }

      if (op == "-")
      {
         return check({a.low - b.high, a.high - b.low}, "difference");
      }

      if (op == "*")
      {
         return check(corners(a, b, std::multiplies<>()), "product");
      }

      if (op != "/" && op != "%")
      {
         return kBoolRange;
      }

      if (b.low <= 0 && b.high >= 0)
      {
         refuse(where_, ": divisor range ", b.text(), " contains 0");
      }

      return op == "/" ? check(corners(a, b, formula_math::divide), "quotient")
                       : check(remainder_range(a, b), "remainder");
   }

   Bounds shift(const std::string& op, const Bounds& a, const Bounds& b) const
   {
      if (b.low < 0 || b.high > kShiftMax)
      {
         refuse(where_, ": shift amount range ", b.text(), " must lie within [0, ", kShiftMax, "]");
      }

      return corners(a, b, [&](int64_t value, int64_t by)
      {
         return op == "<<" ? value * (int64_t{1} << by) : value >> by;
      });
   }

   Bounds call(const std::string& name, const std::vector<Bounds>& r) const
   {
      constexpr size_t kThird = 2;

      if (name == "if")
      {
         return joined({r[1], r[kThird]});
      }

      if (name == "min")
      {
         return {std::min(r[0].low, r[1].low), std::min(r[0].high, r[1].high)};
      }

      if (name == "max")
      {
         return {std::max(r[0].low, r[1].low), std::max(r[0].high, r[1].high)};
      }

      if (name == "clamp")
      {
         const Bounds& highest = r[kThird];
         return {std::max(r[1].low, std::min(highest.low, r[0].low)),
                 std::max(r[1].high, std::min(highest.high, r[0].high))};
      }

      if (name == "abs")
      {
         return r[0].low >= 0    ? r[0]
                : r[0].high <= 0 ? check({-r[0].high, -r[0].low}, "abs")
                                 : check({0, std::max(-r[0].low, r[0].high)}, "abs");
      }

      if (name == "isqrt" || name == "isqrt_ceil")
      {
         if (r[0].low < 0)
         {
            refuse(where_, ": ", name, "() argument can be negative (", r[0].text(), ")");
         }

         auto root = name == "isqrt" ? formula_math::isqrt : formula_math::isqrt_ceil;
         return {root(r[0].low), root(r[0].high)};
      }

      return formula_math::is_helper(name) ? check(helper(name, r), name + "()") : formula(name, r, where_);
   }

   /// The range of a named formula called with some ranges, which its declared ones must hold.
   Bounds formula(const std::string& name, const std::vector<Bounds>& given, const std::string& place) const
   {
      const Formula& called = scope_->formulas.at(name);
      Ranges inputs;

      for (size_t i = 0; i < called.inputs.size(); i++)
      {
         const std::string& input = called.inputs[i];
         const Bounds& declared = called.ranges.at(input);

         if (!declared.holds(given[i]))
         {
            refuse(place, ": ", name, "() argument ", input, " can reach ", given[i].text(),
                   ", outside its declared range ", declared.text());
         }

         inputs[input] = given[i];
      }

      return called.range.clamp(bounds_of(called.tree, inputs, called.constants, place));
   }

   Bounds helper(const std::string& name, const std::vector<Bounds>& r) const
   {
      const PipelineBattle& battle = scope_->battle;

      if (name == "stage_scale")
      {
         constexpr size_t kStage = 2;
         return stage_scale(name, r[0], r[1], r[kStage]);
      }

      if (name == "staged" || name == "accuracy_staged")
      {
         auto index = static_cast<int64_t>(stage_index(name));
         return stage_scale(name, {index, index}, r[0], r[1]);
      }

      if (name == "crit_chance" || name == "crit_out_of")
      {
         Bounds stages = battle.stages[stage_index(name)].range.clamp(r[0]);
         std::vector<int64_t> odds;

         for (int64_t stage = stages.low; stage <= stages.high; stage++)
         {
            Ratio at = formula_math::crit_odds(battle, stage, name);
            odds.push_back(name == "crit_chance" ? at.number : at.of);
         }

         return Bounds::around(odds);
      }

      for (size_t i = 0; i < r.size(); i++)
      {
         if (r[i].low < 0 && !(name == "pow2" && i == 1))
         {
            refuse(where_, ": ", name, "() argument ", i + 1, " can be negative (", r[i].text(), ")");
         }
      }

      if (name == "type_scale")
      {
         return type_scale(battle.chart, r[0]);
      }

      if (name == "mulq8")
      {
         if (r[0].high * r[1].high > INT32_MAX)
         {
            refuse(where_, ": mulq8() product can leave int32");
         }

         return {r[0].low * r[1].low >> kQ8Shift, r[0].high * r[1].high >> kQ8Shift};
      }

      if (formula_math::pow2(r[0].high, r[1].high) > INT32_MAX)
      {
         refuse(where_, ": pow2() can leave int32");
      }

      return {formula_math::pow2(r[0].low, r[1].low), formula_math::pow2(r[0].high, r[1].high)};
   }

   size_t stage_index(const std::string& name) const
   {
      try
      {
         return formula_math::stage_for(scope_->battle, name);
      }
      catch (const ManifestError& e)
      {
         refuse(where_, ": ", e.what());
      }
   }

   Bounds stage_scale(const std::string& name, const Bounds& ids, const Bounds& value, const Bounds& stage) const
   {
      const std::vector<StageScale>& stages = scope_->battle.stages;
      auto count = static_cast<int64_t>(stages.size());
      int64_t first = std::max<int64_t>(ids.low, 0);
      int64_t last = std::min(ids.high, count - 1);
      std::vector<Bounds> found;

      if (ids.low < 0 || ids.high >= count || first > last)
      {
         // The number of no stage: x1.
         found.push_back(value);
      }

      for (int64_t i = first; i <= last; i++)
      {
         const StageScale& scale = stages[static_cast<size_t>(i)];
         Bounds at = scale.range.clamp(stage);

         if (scale.table)
         {
            found.push_back(table_scale(name, scale, at, value));
         }
         else if (scale.formula)
         {
            found.push_back(formula(*scale.formula, {value, at},
                                    message(where_, ": ", name, "() (stage ", i, "'s formula)")));
         }
         else
         {
            found.push_back(value);
         }
      }

      return joined(found);
   }

   Bounds table_scale(const std::string& name, const StageScale& scale, const Bounds& at, const Bounds& value) const
   {
      std::vector<int64_t> products;
      std::vector<int64_t> scaled;

      for (int64_t stage = at.low; stage <= at.high; stage++)
      {
         const Ratio& ratio = scale.table->at(static_cast<size_t>(stage - scale.range.low));

         for (int64_t end : {value.low, value.high})
         {
            products.push_back(end * ratio.number);
            scaled.push_back(formula_math::apply_ratio(end, ratio));
         }
      }

      if (!kInt32Range.holds(Bounds::around(products)))
      {
         refuse(where_, ": ", name, "() product can leave int32");
      }

      return Bounds::around(scaled);
   }

   Bounds type_scale(const ChartScale& chart, const Bounds& value) const
   {
      auto hold = [this](bool is_inside)
      {
         if (!is_inside)
         {
            refuse(where_, ": type_scale() can leave int32");
         }
      };

      auto with = [](std::vector<int64_t> values, int64_t neutral)
      {
         values.push_back(neutral);
         return Bounds::around(values);
      };

      if (chart.combine == "exponent")
      {
         Bounds powers = with(chart.exps, 0);
         int64_t down = chart.types * powers.low;
         int64_t up = chart.types * powers.high;
         hold(formula_math::pow2(value.high, up) <= INT32_MAX);
         return {formula_math::pow2(value.low, down), formula_math::pow2(value.high, up)};
      }

      Bounds factor = with(chart.factors, kQ8One);

      if (chart.combine == "sequential")
      {
         Bounds scaled = value;

         for (int64_t i = 0; i < chart.types; i++)
         {
            hold(scaled.high * factor.high <= INT32_MAX);
            scaled = {scaled.low * factor.low >> kQ8Shift, scaled.high * factor.high >> kQ8Shift};
         }

         return {std::min(scaled.low, value.low), std::max(scaled.high, value.high)};
      }

      Bounds all = {kQ8One, kQ8One};

      for (int64_t i = 0; i < chart.types; i++)
      {
         all = {std::min(kU16Max, all.low * factor.low >> kQ8Shift),
                std::min(kU16Max, all.high * factor.high >> kQ8Shift)};
      }

      all = {std::min(all.low, kQ8One), std::max(all.high, kQ8One)};
      hold(value.high * all.high <= INT32_MAX);
      return {value.low * all.low >> kQ8Shift, value.high * all.high >> kQ8Shift};
   }

   const Ranges& ranges_;
   const Constants& constants_;
   const std::string& where_;
   const PipelineScope* scope_;
};

} // namespace

Bounds bounds_of(const FormulaNode& node, const Ranges& ranges, const Constants& constants, const std::string& where,
                 const PipelineScope* scope)
{
   return Analysis(ranges, constants, where, scope).of(node);
}

} // namespace jasper
