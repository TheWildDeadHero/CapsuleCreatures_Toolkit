/// @file
/// See pure_builder.h.
#include "compilers/effects/pure_builder.h"

#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/manifests.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

PureValue number_value(Wide number)
{
   return {.kind = PureValue::Kind::Number, .number = number};
}

PureValue local_value(const std::string& name)
{
   return {.kind = PureValue::Kind::Local, .number = 0, .name = name};
}

PureValue operation_value(const std::string& op, std::vector<PureValue> values)
{
   PureValue made = {.kind = PureValue::Kind::Operation, .number = 0, .name = op};
   made.values = std::move(values);
   return made;
}

/// A reading of one of the battlers every handler knows.
PureValue battler_value(const char* name, const std::string& who)
{
   int subject = index_of(battlers(), who);

   if (subject < 0)
   {
      throw ManifestError(json::repr(who) + " is not in list");
   }

   PureValue made = {.kind = PureValue::Kind::Read};
   made.index = index_of(ref_names(), name);
   made.subject = subject;
   return made;
}

} // namespace

PureBuilder::PureBuilder(Compiler& compiler) :
   compiler_(compiler)
{
}

PureHandler PureBuilder::handler(const json::Object& node)
{
   PureHandler made;

   if (const json::Value* when = node.find("when"))
   {
      made.when = value(*when);
   }

   made.body = body(node.array("body"));
   return made;
}

bool PureBuilder::knows(const std::string& name) const
{
   return std::ranges::any_of(blocks_, [&](const std::set<std::string>& block) { return block.contains(name); });
}

std::vector<PureStatement> PureBuilder::body(const json::Array* nodes)
{
   blocks_.emplace_back();
   std::vector<PureStatement> found;

   for (const json::Object* node : statements_in(nodes))
   {
      if (std::optional<PureStatement> one = statement(*node))
      {
         found.push_back(std::move(*one));
      }
   }

   blocks_.pop_back();
   return found;
}

std::optional<PureStatement> PureBuilder::statement(const json::Object& node)
{
   std::string kind = node.text_or(kStatement, "");

   if (kind == "let")
   {
      return let(node);
   }

   if (kind == "assign")
   {
      return assign(node);
   }

   if (kind == "if")
   {
      PureStatement made = {.kind = PureStatement::Kind::If, .value = value(value_of(node, "cond"))};
      made.then = body(node.array("then"));
      made.other = body(node.array("else"));
      return made;
   }

   if (kind == "modify")
   {
      return modify(node);
   }

   if (kind == "return")
   {
      return PureStatement{.kind = PureStatement::Kind::Return};
   }

   if (kind != kComment)
   {
      compiler_.error("pure", &node, {{"what", message("`", kind, "`")}});
   }

   return std::nullopt;
}

PureStatement PureBuilder::modify(const json::Object& node)
{
   const json::Value& given = value_of(node, "value");
   std::optional<Wide> times = number_in(given);
   bool is_factor = node.get("mode").is("by") && times;
   PureStatement made = {.kind = PureStatement::Kind::Modify,
                         .value = is_factor ? number_value(*times * kFactorOne) : value(given)};
   made.mode = std::max(0, manifests::place_in(modify_modes(), node.get("mode")));
   return made;
}

PureStatement PureBuilder::let(const json::Object& node)
{
   const std::string& name = text_of(node, "name");

   if (knows(name))
   {
      compiler_.error("redeclared", &node, {{"name", name}});
   }

   PureStatement made = {.kind = PureStatement::Kind::Set, .value = value(value_of(node, "value"))};
   made.name = name;
   made.declares = true;
   blocks_.back().insert(name);
   return made;
}

std::optional<PureStatement> PureBuilder::assign(const json::Object& node)
{
   const std::string* name = child_of(node, "target").text("name");

   if (name == nullptr)
   {
      compiler_.error("pure", &node, {{"what", "writing a ref"}});
      return std::nullopt;
   }

   if (!knows(*name))
   {
      compiler_.error("undeclared", &node, {{"name", *name}});
      return std::nullopt;
   }

   PureValue given = value(value_of(node, "value"));
   const std::string& op = text_of(node, "op");
   PureStatement made = {.kind = PureStatement::Kind::Set,
                         .value = op == "=" ? given : operation_value(op.substr(0, 1), {local_value(*name), given})};
   made.name = *name;
   return made;
}

PureValue PureBuilder::value(const json::Value& node, const std::string& expected)
{
   if (std::optional<Wide> number = number_in(node))
   {
      return number_value(saturated(*number));
   }

   const json::Object* tree = node.object();

   if (tree == nullptr)
   {
      compiler_.error("syntax", nullptr, {{"text", "not an expression: " + json::repr(node)}});
      return number_value(0);
   }

   if (const std::string* decimals = tree->text("dec"))
   {
      return number_value(decimal_factor(*decimals));
   }

   if (const std::string* name = tree->text("name"))
   {
      return knows(*name) ? local_value(*name) : number_value(compiler_.name_value(*tree, expected).id.value_or(0));
   }

   if (const std::string* who = tree->text("subject"))
   {
      return battler_value("battler", *who);
   }

   if (const std::string* name = tree->text("ref"))
   {
      return reference(*tree, *name);
   }

   if (const std::string* name = tree->text("call"))
   {
      return call(*tree, *name, expected);
   }

   return operation(*tree);
}

PureValue PureBuilder::reference(const json::Object& node, const std::string& name)
{
   if (name == "value")
   {
      return {.kind = PureValue::Kind::Given};
   }

   auto [head, field] = split_once(name, '.');
   bool is_battlers = name.find('.') != std::string::npos && head != "move" && head != "field" && head != "side";

   if (is_battlers && !contains(battlers(), head))
   {
      return refused("point-subject", node, "name", head);
   }

   if (const std::string* of = node.text("of"); of != nullptr && !contains(battlers(), *of))
   {
      return refused("point-subject", node, "name", *of);
   }

   std::optional<ResolvedRef> found = compiler_.resolve(node);

   if (!found)
   {
      return number_value(0);
   }

   if (found->form == ResolvedRef::Form::Role)
   {
      return refused("pure", node, "what", "record roles");
   }

   if (found->form == ResolvedRef::Form::ItemQuery)
   {
      return refused("pure", node, "what", message(kTransformsWith, "() (transformation rules)"));
   }

   bool is_question = found->form == ResolvedRef::Form::Has;
   PureValue made = {.kind = is_question ? PureValue::Kind::Ask : PureValue::Kind::Read};
   made.index = is_question ? found->first : index_of(ref_names(), found->spec->name);
   made.subject = found->subject;
   made.argument = is_question ? found->second : found->first;
   return made;
}

PureValue PureBuilder::refused(std::string_view code, const json::Object& node, std::string_view field,
                               const std::string& what)
{
   compiler_.error(code, &node, {{field, what}});
   return number_value(0);
}

PureValue PureBuilder::call(const json::Object& node, const std::string& name, const std::string& expected)
{
   const json::Array& operands = list_of(node, "args");

   if (!compiler_.check_call(node, name, count_of(operands)))
   {
      return number_value(0);
   }

   if (draws(name))
   {
      return refused("pure", node, "what", name + "() (it draws)");
   }

   if (name != "is_foe" && name != "is_ally")
   {
      PureValue made = {.kind = PureValue::Kind::Call, .number = 0, .name = name};
      made.values = mapped(operands, [&](const json::Value& one) { return value(one, expected); });
      return made;
   }

   std::vector<PureValue> sides;

   for (const json::Value& one : operands)
   {
      const std::string* who = one.object() != nullptr ? one.object()->text("subject") : nullptr;

      if (who == nullptr)
      {
         return refused("point-subject", node, "name", format_expression(one));
      }

      sides.push_back(battler_value("side", *who));
   }

   return operation_value(name == "is_foe" ? "!=" : "==", std::move(sides));
}

PureValue PureBuilder::operation(const json::Object& node)
{
   const std::string& op = text_of(node, "op");
   const json::Array& operands = list_of(node, "args");
   const json::Value& first = operand_of(operands, 0);

   if (op == "not" || op == "neg")
   {
      return operation_value(op, {value(first)});
   }

   const json::Value& second = operand_of(operands, 1);
   PureValue left = value(first, compiler_.static_kind(second));
   PureValue right = value(second, compiler_.static_kind(first));
   compiler_.range_of_operation(node);
   return operation_value(op, {std::move(left), std::move(right)});
}

} // namespace jasper::effects
