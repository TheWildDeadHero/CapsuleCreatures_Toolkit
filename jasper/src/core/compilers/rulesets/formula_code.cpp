/// @file
/// See formula_code.h.
#include "compilers/rulesets/formula_code.h"

#include <algorithm>
#include <set>
#include <vector>

#include "text.h"

namespace jasper::formula_code
{

namespace
{

constexpr const char* kContextHelper = "type_scale";

/// The engine's functions behind the pipelines' helpers.
const std::map<std::string, std::string> kHelpers = {
   {"staged", "battle::pipeline_staged"},
   {"accuracy_staged", "battle::pipeline_accuracy_staged"},
   {"stage_scale", "battle::pipeline_stage_scale"},
   {"crit_chance", "battle::pipeline_crit_chance"},
   {"crit_out_of", "battle::pipeline_crit_out_of"},
   {"mulq8", "rules::mulq8"},
   {"pow2", "rules::pow2"},
   {kContextHelper, "battle::pipeline_type_scale"}};

const std::set<std::string> kLogical = {"&&", "||"};
const std::set<std::string> kComparisons = {"<", "<=", ">", ">=", "==", "!="};
const std::set<std::string> kFunctionsOf32 = {"clamp", "min", "max", "abs"};
const std::set<std::string> kRoots = {"isqrt", "isqrt_ceil"};

std::string call_code(const std::string& name, const std::vector<std::string>& arguments)
{
   std::string all = join(arguments, ", ");

   if (name == "if")
   {
      return message("((", arguments.front(), ") != 0 ? (", arguments[1], ") : (", arguments.back(), "))");
   }

   if (kFunctionsOf32.contains(name))
   {
      return message("rules::", name, "32(", all, ")");
   }

   if (kRoots.contains(name))
   {
      return message("rules::", name, "(", all, ")");
   }

   auto helper = kHelpers.find(name);
   return message(helper != kHelpers.end() ? helper->second : kFormulaPrefix + name,
                  name == kContextHelper ? "(ctx, " : "(", all, ")");
}

} // namespace

std::string of(const FormulaNode& node, const Constants& constants, const std::map<std::string, std::string>& names)
{
   std::vector<std::string> parts;
   std::ranges::transform(node.parts, std::back_inserter(parts),
                          [&](const FormulaNode& part) { return of(part, constants, names); });

   switch (node.kind)
   {
   case FormulaNode::Kind::Number:
      return message("int32_t{", node.text, "}");

   case FormulaNode::Kind::Variable:
   {
      auto found = names.find(node.text);
      return found != names.end() ? found->second : node.text;
   }

   case FormulaNode::Kind::Constant:
      return message("int32_t{", constants.at(node.text), "}");

   case FormulaNode::Kind::Unary:
      return node.text == "!" ? message("int32_t(", parts.front(), " == 0)")
                              : message("(", node.text, parts.front(), ")");

   case FormulaNode::Kind::Binary:
      return kLogical.contains(node.text)
                ? message("int32_t((", parts.front(), " != 0) ", node.text, " (", parts.back(), " != 0))")
                : message(kComparisons.contains(node.text) ? "int32_t(" : "(", parts.front(), " ", node.text, " ",
                          parts.back(), ")");

   default:
      return call_code(node.text, parts);
   }
}

} // namespace jasper::formula_code
