/// @file
/// See effect_compiler.h. Here: the ranges of values.
#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/rulesets/formula_bounds.h"
#include "errors.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr const char* kPlace = "effect";

/// The largest number a range holds: what is written beyond it only has to stay out of every limit.
constexpr int kFarBits = 62;
constexpr Wide kFar = Wide{1} << kFarBits;

Bounds exactly(Wide number)
{
   int64_t held = static_cast<int64_t>(std::clamp(number, -kFar, kFar));
   return {held, held};
}

Bounds shift_counts(Bounds range)
{
   return {shift_count(range.low), shift_count(range.high)};
}

/// The range of a rule that the formulas know too.
Bounds range_of_formula(FormulaNode::Kind kind, const std::string& name, const std::vector<Bounds>& given)
{
   FormulaNode node = {.kind = kind, .text = name};
   Ranges ranges;

   for (const Bounds& range : given)
   {
      std::string variable = std::to_string(ranges.size());
      ranges.emplace(variable, range);
      node.parts.push_back({.kind = FormulaNode::Kind::Variable, .text = variable});
   }

   return bounds_of(node, ranges, {}, kPlace);
}

/// Whether ranges are all known.
bool are_known(const std::vector<std::optional<Bounds>>& ranges)
{
   return std::ranges::all_of(ranges, [](const std::optional<Bounds>& range) { return range.has_value(); });
}

} // namespace

std::optional<Bounds> Compiler::range_of(const json::Value& node)
{
   if (std::optional<Wide> number = number_in(node))
   {
      return exactly(*number);
   }

   const json::Object* tree = node.object();

   if (tree == nullptr)
   {
      return std::nullopt;
   }

   if (const std::string* decimals = tree->text("dec"))
   {
      return exactly(decimal_factor(*decimals));
   }

   if (tree->contains("subject"))
   {
      return Bounds{0, kMaxBattlers - 1};
   }

   if (const std::string* name = tree->text("name"))
   {
      const Local* local = scope_.find(*name);
      return local != nullptr ? local->range : Bounds{0, *name == kNone ? kMaxWord : kMaxId16};
   }

   if (const std::string* name = tree->text("ref"))
   {
      return range_of_ref(*name);
   }

   return tree->contains("call") ? range_of_call(*tree) : range_of_operation(*tree);
}

std::optional<Bounds> Compiler::range_of_ref(const std::string& name)
{
   if (name != "value")
   {
      const RefSpec* spec = spec_of(name);
      return spec != nullptr ? std::optional(spec->range) : std::nullopt;
   }

   if (!context_.is_in_point)
   {
      return context_.spec != nullptr ? context_.spec->value : std::nullopt;
   }

   const Bounds* range = catalog_.points().find(context_.hook);
   return range != nullptr ? std::optional(*range) : std::nullopt;
}

std::optional<Bounds> Compiler::range_of_operation(const json::Object& node)
{
   std::string op = node.text_or("op", "");

   if (op == "and" || op == "or" || op == "not" || compares(op))
   {
      return kBoolRange;
   }

   std::vector<std::optional<Bounds>> given;

   for (const json::Value& operand : list_of(node, "args"))
   {
      given.push_back(range_of(operand));
   }

   if (!are_known(given) || given.empty())
   {
      return std::nullopt;
   }

   Bounds a = *given.front();

   if (op == "neg")
   {
      return saturating(node, -Wide{a.high}, -Wide{a.low}, "negation");
   }

   Bounds b = *given.back();

   if (op == "+")
   {
      return corners(node, a, b, [](Wide x, Wide y) { return x + y; }, "sum");
   }

   if (op == "-")
   {
      return corners(node, a, b, [](Wide x, Wide y) { return x - y; }, "difference");
   }

   if (op == "*")
   {
      return corners(node, a, b, [](Wide x, Wide y) { return x * y; }, "product");
   }

   if (op == "<<")
   {
      return corners(node, a, shift_counts(b), [](Wide x, Wide y) { return x * (Wide{1} << static_cast<int>(y)); },
                     "shift");
   }

   if (op == ">>")
   {
      return corners(node, a, shift_counts(b), [](Wide x, Wide y) { return x >> static_cast<int>(y); }, "shift");
   }

   if (op == "/" || op == "%")
   {
      return division(node, op, a, b, op == "/" ? "quotient" : "remainder");
   }

   return std::nullopt;
}

Bounds Compiler::division(const json::Object& node, const std::string& op, Bounds a, Bounds b, const char* what)
{
   // The divisors below and above 0 apart; by 0 the engine gives 0.
   std::vector<Bounds> found;

   for (Bounds part : {Bounds{b.low, std::min<int64_t>(b.high, -1)}, Bounds{std::max<int64_t>(b.low, 1), b.high}})
   {
      if (part.low <= part.high)
      {
         found.push_back(range_of_formula(FormulaNode::Kind::Binary, op, {a, part}));
      }
   }

   if (b.low <= 0 && b.high >= 0)
   {
      found.push_back({0, 0});
   }

   return saturating(node, std::ranges::min(mapped(found, &Bounds::low)),
                     std::ranges::max(mapped(found, &Bounds::high)), what);
}

Bounds Compiler::corners(const json::Object& node, Bounds a, Bounds b, Wide (*compute)(Wide, Wide), const char* what)
{
   auto [low, high] =
      std::minmax({compute(a.low, b.low), compute(a.low, b.high), compute(a.high, b.low), compute(a.high, b.high)});
   return saturating(node, low, high, what);
}

Bounds Compiler::saturating(const json::Object& node, Wide low, Wide high, const char* what)
{
   if (low < INT32_MIN || high > INT32_MAX)
   {
      warn("saturation", &node, {{"what", what}, {"lo", number_node(low)}, {"hi", number_node(high)}});
   }

   return {saturated(low), saturated(high)};
}

std::optional<Bounds> Compiler::range_of_call(const json::Object& node)
{
   const std::string& name = text_of(node, "call");

   if (name == "chance" || name == "is_foe" || name == "is_ally" || name == "odds")
   {
      return kBoolRange;
   }

   const Arity* takes = functions().find(name);

   if (takes == nullptr)
   {
      return std::nullopt;
   }

   std::vector<std::optional<Bounds>> known;

   for (const json::Value& operand : list_of(node, "args"))
   {
      known.push_back(range_of(operand));
   }

   if (!are_known(known) || known.empty())
   {
      return std::nullopt;
   }

   std::vector<Bounds> given = mapped(known, [](const std::optional<Bounds>& range) { return *range; });
   Bounds first = given.front();
   Bounds last = given.back();

   if (name == "pick")
   {
      if (given.size() == 1)
      {
         return std::nullopt;
      }

      std::vector<Bounds> choices(given.begin() + 1, given.end());
      return Bounds{std::ranges::min(mapped(choices, &Bounds::low)), std::ranges::max(mapped(choices, &Bounds::high))};
   }

   if (name == "rand")
   {
      return Bounds{0, std::max<int64_t>(0, first.high - 1)};
   }

   if (count_of(given) != takes->least)
   {
      return std::nullopt;
   }

   if (name == "between")
   {
      return Bounds{first.low, std::max(first.low, last.high)};
   }

   if (name == "scale")
   {
      return corners(node, first, last, [](Wide x, Wide y) { return (x * y) >> kFactorShift; }, "scale");
   }

   try
   {
      return range_of_formula(FormulaNode::Kind::Call, name, given);
   }
   catch (const ManifestError&)
   {
      return saturating(node, -Wide{first.high}, std::max(-Wide{first.low}, Wide{first.high}), "abs");
   }
}

// The range of an expression by itself --------------------------------------------------------------------------------

std::optional<Bounds> Compiler::range_in(const Catalog& catalog, const json::Object& handler,
                                         const json::Value& expression, const json::Object& holder)
{
   Compiler compiler(catalog, {});
   const std::string* point = handler.text("point");
   std::string hook = point != nullptr ? *point : handler.text_or("on", handler.text_or("phase", ""));
   compiler.context_ = {
      .hook = hook, .spec = point != nullptr ? nullptr : hooks::find(hook), .is_in_point = point != nullptr};

   try
   {
      compiler.declare_before(handler.array("body"), holder);
      return compiler.range_of(expression);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

/// Declares the locals that stand before a statement.
/// @return whether the statement was found
bool Compiler::declare_before(const json::Array* body, const json::Object& holder)
{
   for (const json::Object* one : statements_in(body))
   {
      if (one == &holder)
      {
         return true;
      }

      declare_from(*one);

      for (const std::string& key : body_keys())
      {
         if (declare_before(one->array(key), holder))
         {
            return true;
         }
      }
   }

   return false;
}

void Compiler::declare_from(const json::Object& node)
{
   if (is_statement(node, "let"))
   {
      const json::Value& given = value_of(node, "value");
      std::string kind = static_kind(given);
      declare(text_of(node, "name"), node, kind.empty() ? kInt : kind, range_of(given));
   }
   else if (is_statement(node, "for"))
   {
      declare(text_of(node, "var"), node, kBattler, Bounds{0, kMaxBattlers - 1});
   }
   else if (is_statement(node, "ask"))
   {
      declare(text_of(node, "into"), node, kInt, std::nullopt);
   }
   else if (is_statement(node, "assign"))
   {
      const json::Object* target = node.child("target");

      if (const std::string* name = target != nullptr ? target->text("name") : nullptr)
      {
         scope_.forget_range(*name);
      }
   }
}

} // namespace jasper::effects
