/// @file
/// See pure_writer.h.
#include "compilers/effects/pure_writer.h"

#include "collections.h"
#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_refs.h"
#include "compilers/rulesets/ruleset_writer.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr const char* kIndent = "   ";

std::string operator_function(const std::string& op)
{
   static const std::map<std::string, std::string> names =
   {
      {"+", "sat_add"}, {"-", "sat_sub"}, {"*", "sat_mul"}, {"/", "safe_div"}, {"%", "safe_mod"}, {"<<", "sat_shl"},
      {">>", "arith_shr"},
   };
   return "effect::" + names.at(op);
}

std::string code_of(const PureValue& node);

std::string code_of_operation(const std::string& op, const std::vector<std::string>& values)
{
   const std::string& first = values.front();
   const std::string& last = values.back();

   if (op == "and" || op == "or")
   {
      return message("int32_t((", first, ") != 0 ", op == "and" ? "&&" : "||", " (", last, ") != 0)");
   }

   if (op == "not")
   {
      return message("int32_t((", first, ") == 0)");
   }

   if (op == "neg")
   {
      return message("effect::sat_neg(", first, ")");
   }

   if (compares(op))
   {
      return message("int32_t((", first, ") ", op, " (", last, "))");
   }

   return message(operator_function(op), "(", first, ", ", last, ")");
}

std::string code_of_call(const std::string& name, const std::vector<std::string>& values)
{
   if (keeps_kind(name))
   {
      return message("effect::", name, "_value(", join(values, ", "), ")");
   }

   if (name == "abs")
   {
      return message("effect::sat_abs(", values.front(), ")");
   }

   if (name == "scale")
   {
      return message("effect::mul_q8(", values.front(), ", ", values.back(), ")");
   }

   return message("effect::pick_value(", values.front(), ", {", join({values.begin() + 1, values.end()}, ", "), "})");
}

std::string code_of(const PureValue& node)
{
   switch (node.kind)
   {
   case PureValue::Kind::Number:
      return node.number == INT32_MIN ? "INT32_MIN"
                                      : message("int32_t{", json::words(number_node(node.number)), "}");

   case PureValue::Kind::Local:
      return "l_" + node.name;

   case PureValue::Kind::Given:
      return "v";

   case PureValue::Kind::Ask:
      return message("int32_t(effect::point_has(c, effect::HasKind::",
                     ruleset_writer::camel(at(has_kinds(), node.index)), ", ", node.subject, ", ", node.argument, "))");

   case PureValue::Kind::Read:
      return message("effect::point_get(c, effect::Ref::", ruleset_writer::camel(at(ref_names(), node.index)), ", ",
                     node.subject, ", ", node.argument, ")");

   case PureValue::Kind::Operation:
      return code_of_operation(node.name, mapped(node.values, code_of));

   case PureValue::Kind::Call:
      return code_of_call(node.name, mapped(node.values, code_of));
   }

   return "";
}

using Lines = std::vector<std::string>;

void write_body(Lines& lines, const std::vector<PureStatement>& body, const std::string& lead);

void write_block(Lines& lines, const std::vector<PureStatement>& body, const std::string& lead)
{
   lines.push_back(lead + "{");
   write_body(lines, body, lead + kIndent);
   lines.push_back(lead + "}");
}

void write_body(Lines& lines, const std::vector<PureStatement>& body, const std::string& lead)
{
   for (const PureStatement& statement : body)
   {
      std::string value = code_of(statement.value);

      switch (statement.kind)
      {
      case PureStatement::Kind::Set:
         lines.push_back(message(lead, statement.declares ? "int32_t " : "", "l_", statement.name, " = ", value, ";"));

         if (statement.declares)
         {
            lines.push_back(message(lead, "(void)l_", statement.name, ";"));
         }
         break;

      case PureStatement::Kind::If:
         lines.push_back(message(lead, "if ((", value, ") != 0)"));
         write_block(lines, statement.then, lead);

         if (!statement.other.empty())
         {
            lines.push_back(lead + "else");
            write_block(lines, statement.other, lead);
         }
         break;

      case PureStatement::Kind::Modify:
         lines.push_back(message(lead, "v = effect::modify_value(effect::ModifyMode::",
                                 ruleset_writer::camel(at(modify_modes(), statement.mode)), ", v, ", value, ");"));
         break;

      case PureStatement::Kind::Return:
         lines.push_back(lead + "return v;");
         break;
      }
   }
}

} // namespace

std::string write_points(const std::vector<PointFunction>& points, const std::string& name)
{
   const std::string indent = kIndent;
   const std::string deeper = indent + kIndent;
   Lines lines;
   int number = 0;

   for (const PointFunction& point : points)
   {
      append(lines, Lines{message("/// ", point.label, "."),
                          message("[[maybe_unused]] static int32_t point_", number++,
                                  "(effect::PointCtx& c, int32_t v)"),
                          "{", indent + "(void)c;"});

      if (point.function.when)
      {
         append(lines, Lines{message(indent, "if ((", code_of(*point.function.when), ") == 0)"), indent + "{",
                             deeper + "return v;", indent + "}"});
      }

      write_body(lines, point.function.body, indent);
      append(lines, Lines{indent + "return v;", "}", ""});
   }

   append(lines, Lines{"/// Runs point handler @p fn on @p v.",
                       message("int32_t ", name, "(uint16_t fn, effect::PointCtx& c, int32_t v)"), "{",
                       indent + "switch (fn)", indent + "{"});

   for (int i = 0; i < number; i++)
   {
      append(lines, Lines{message(indent, "case ", i, ":"), message(deeper, "return point_", i, "(c, v);")});
   }

   append(lines, Lines{indent + "default:", deeper + "(void)c;", deeper + "return v;", indent + "}", "}"});
   return join(lines, "\n") + "\n";
}

} // namespace jasper::effects
