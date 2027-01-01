/// @file
/// See when_rules.h.
#include "compilers/battles/when_rules.h"

#include <algorithm>

#include "collections.h"
#include "compilers/rulesets/formula_bounds.h"
#include "compilers/rulesets/formula_parser.h"

namespace jasper::battles::when_rules
{

namespace
{

/// What a condition can be.
struct Truth
{
   bool no;
   bool yes;
};

Truth compare(const std::string& op, const Bounds& a, const Bounds& b)
{
   bool apart = a.high < b.low || b.high < a.low;
   bool same = a.low == a.high && b.low == b.high && a.low == b.low;
   bool sure = same;
   bool never = apart;

   if (op == "<")
   {
      sure = a.high < b.low;
      never = a.low >= b.high;
   }
   else if (op == "<=")
   {
      sure = a.high <= b.low;
      never = a.low > b.high;
   }
   else if (op == ">")
   {
      sure = a.low > b.high;
      never = a.high <= b.low;
   }
   else if (op == ">=")
   {
      sure = a.low >= b.high;
      never = a.high < b.low;
   }
   else if (op == "!=")
   {
      std::swap(sure, never);
   }

   return {!sure, sure || !never};
}

Truth truth(const FormulaNode& node, const Ranges& ranges, const WhenScope& scope, const std::string& where)
{
   static const std::vector<std::string> kComparisons = {"<", "<=", ">", ">=", "==", "!="};

   if (node.kind == FormulaNode::Kind::Unary && node.text == "!")
   {
      Truth given = truth(node.parts[0], ranges, scope, where);
      return {given.yes, given.no};
   }

   if (node.kind == FormulaNode::Kind::Binary && (node.text == "&&" || node.text == "||"))
   {
      Truth a = truth(node.parts[0], ranges, scope, where);
      Truth b = truth(node.parts[1], ranges, scope, where);
      return node.text == "&&" ? Truth{a.no || b.no, a.yes && b.yes} : Truth{a.no && b.no, a.yes || b.yes};
   }

   if (node.kind == FormulaNode::Kind::Binary && contains(kComparisons, node.text))
   {
      return compare(node.text, bounds_of(node.parts[0], ranges, scope.constants, where),
                     bounds_of(node.parts[1], ranges, scope.constants, where));
   }

   Bounds range = bounds_of(node, ranges, scope.constants, where);
   return {range.low <= 0 && range.high >= 0, range.low != 0 || range.high != 0};
}

} // namespace

const std::vector<std::string>& item_triggers()
{
   static const std::vector<std::string> kItemTriggers = {"item_use", "trade"};
   return kItemTriggers;
}

GrowthRule compile(const json::Value& text, const json::Value& on, const std::shared_ptr<const WhenScope>& scope,
                   const std::string& where, const std::string& owner)
{
   const std::vector<std::string>& all = WhenScope::triggers();
   const json::Array* given = on.array();
   auto is_unknown = [&](const json::Value& trigger) { return position(all, trigger) < 0; };

   if (!on.is_null() && (given == nullptr || given->empty() || std::ranges::any_of(*given, is_unknown)))
   {
      refuse(where, ".on: a list of triggers (", join(all, ", "), ")");
   }

   std::vector<std::string> wanted = kept(all, [&](const std::string& trigger)
   {
      return given == nullptr || given->contains(trigger);
   });
   std::string place = where + ".when";
   Ranges ranges = scope->ranges();
   FormulaNode tree = FormulaParser::parse(text, scope->inputs.names(), scope->constants, place);
   bounds_of(tree, ranges, scope->constants, place);
   int mask = 0;

   for (const std::string& trigger : wanted)
   {
      int number = index_of(all, trigger);
      Ranges known = ranges;
      known[WhenScope::kTrigger] = {number, number};

      if (!contains(item_triggers(), trigger))
      {
         known[WhenScope::kItem] = {0, 0};
      }

      mask |= truth(tree, known, *scope, place).yes ? 1 << number : 0;
   }

   if (mask == 0)
   {
      refuse(place, ": ", quote(text), " can never hold on ", join(wanted, ", "));
   }

   return {std::move(tree), *text.text(), mask, scope, owner};
}

} // namespace jasper::battles::when_rules
