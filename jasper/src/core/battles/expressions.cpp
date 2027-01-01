/// @file
/// See expressions.h.
#include "battles/expressions.h"

#include <algorithm>

#include "battles/pipelines.h"
#include "battles/structure/formulas.h"
#include "battles/structure/guarded.h"
#include "collections.h"
#include "compilers/battles/when_scope.h"
#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/formula_parser.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits
{

namespace
{

const std::vector<std::string> kBitOperators = {"&", "|", "^", "<<", ">>", "~"};
const std::vector<std::string> kLongOperators = {"<<", ">>", "<=", ">=", "==", "!=", "&&", "||"};

bool is_digit(char c)
{
   return c >= '0' && c <= '9';
}

bool is_letter(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
}

bool is_space(char c)
{
   return c == ' ' || (c >= '\t' && c <= '\r');
}

/// The place behind a run of digits, or of a word's letters and digits.
size_t end_of_run(const std::string& text, size_t at, bool takes_letters)
{
   while (at < text.size() && (is_digit(text[at]) || (takes_letters && is_letter(text[at]))))
   {
      at++;
   }

   return at;
}

/// The place behind a name with its points: "a.b.0".
size_t end_of_name(const std::string& text, size_t start)
{
   size_t at = end_of_run(text, start, true);

   while (at + 1 < text.size() && text[at] == '.' && (is_digit(text[at + 1]) || is_letter(text[at + 1])))
   {
      at = end_of_run(text, at + 1, is_letter(text[at + 1]));
   }

   return at;
}

/// The place behind the character at a place.
size_t end_of_character(const std::string& text, size_t at)
{
   constexpr unsigned char kContinuationMask = 0xC0;
   constexpr unsigned char kContinuation = 0x80;

   do
   {
      at++;
   }
   while (at < text.size() && (static_cast<unsigned char>(text[at]) & kContinuationMask) == kContinuation);

   return at;
}

bool has_function(const ExpressionNames& names, const std::string& name)
{
   return std::ranges::any_of(names.functions, [&](const auto& one) { return one.first == name; });
}

ExpressionPart name_part(const std::string& name, bool is_call, const ExpressionNames* names)
{
   if (is_call)
   {
      return names == nullptr || has_function(*names, name) ? ExpressionPart::Function : ExpressionPart::Unknown;
   }

   if (names == nullptr || contains(names->inputs, name))
   {
      return name.starts_with(battles::kSpeciesPrefix) ? ExpressionPart::Field : ExpressionPart::Input;
   }

   return contains(names->constants, name) ? ExpressionPart::Constant : ExpressionPart::Unknown;
}

ExpressionPart sign_part(const std::string& sign)
{
   if (contains(kBitOperators, sign))
   {
      return ExpressionPart::BitOperator;
   }

   bool is_known = contains(kLongOperators, sign) ||
                   FormulaParser::kSingleOperators.find(sign) != std::string_view::npos;
   return is_known ? ExpressionPart::Operator : ExpressionPart::Invalid;
}

} // namespace

std::vector<std::string> ExpressionNames::words() const
{
   std::vector<std::string> all = inputs;
   append(all, constants);
   append(all, mapped(functions, [](const auto& one) { return one.first; }));
   return distinct(all);
}

namespace expressions
{

std::string precedence()
{
   std::vector<std::vector<std::string>> levels = FormulaParser::levels();
   levels.push_back(FormulaParser::unary_operators());
   return join(mapped(levels, [](const std::vector<std::string>& level) { return join(level, " "); }), " ; ");
}

std::optional<std::string> name_problem(const std::string& name)
{
   bool is_right = !name.empty() && is_letter(name[0]) && end_of_run(name, 0, true) == name.size();
   return is_right ? std::nullopt
                   : std::optional(message("input ", json::repr(name), ": must be an identifier (letters, digits, _)"));
}

std::vector<std::string> constants(const BattleProject& project)
{
   const json::Object* given = project.ruleset().data().child("constants");
   return given != nullptr ? given->keys() : std::vector<std::string>();
}

ExpressionNames of_formula(const BattleProject& project, const std::string& formula)
{
   return {formulas::inputs_of(project, formula), constants(project), FormulaParser::functions()};
}

ExpressionNames of_pipeline(const BattleProject& project, const std::string& pipeline, std::optional<int> before)
{
   ExpressionNames names;

   if (const PipelineContract* contract = pipeline_contracts::find(pipeline))
   {
      names.inputs = contract->inputs;
   }

   int left = before.value_or(INT32_MAX);

   for (const json::Value& step : pipelines::shown_steps(project.ruleset(), pipeline))
   {
      if (left-- <= 0)
      {
         break;
      }

      for (const char* key : {pipelines::kLet, pipelines::kRoll})
      {
         const std::string* name = step.object() != nullptr ? step.object()->text(key) : nullptr;

         if (name != nullptr && !contains(names.inputs, *name))
         {
            names.inputs.push_back(*name);
         }
      }
   }

   names.constants = constants(project);
   append(names.constants, ruleset_compiler::battle_constants());
   names.functions = FormulaParser::functions();
   append(names.functions, formula_math::helpers());

   for (const std::string& name : formulas::named(project))
   {
      int count = count_of(formulas::arguments_of(project, name).value_or(std::vector<std::string>()));
      int place = place_of_first(names.functions, [&](const auto& one) { return one.first == name; });

      if (place < 0)
      {
         names.functions.emplace_back(name, count);
      }
      else
      {
         names.functions[static_cast<size_t>(place)].second = count;
      }
   }

   return names;
}

std::vector<ExpressionSpan> spans(const std::string& text, const ExpressionNames* names)
{
   constexpr size_t kLongSign = 2;
   std::vector<ExpressionSpan> found;
   size_t at = 0;

   while (at < text.size())
   {
      if (is_space(text[at]))
      {
         at++;
         continue;
      }

      size_t end;
      ExpressionPart part;

      if (is_digit(text[at]))
      {
         end = end_of_run(text, at, false);
         part = ExpressionPart::Number;
      }
      else if (is_letter(text[at]))
      {
         end = end_of_name(text, at);
         size_t next = end;

         while (next < text.size() && is_space(text[next]))
         {
            next++;
         }

         part = name_part(text.substr(at, end - at), next < text.size() && text[next] == '(', names);
      }
      else
      {
         end = contains(kLongOperators, text.substr(at, kLongSign)) ? at + kLongSign : end_of_character(text, at);
         part = sign_part(text.substr(at, end - at));
      }

      found.push_back({at, end, part});
      at = end;
   }

   return found;
}

std::optional<std::string> check(const std::string& text, const ExpressionNames& names)
{
   Constants constants;

   for (const std::string& name : names.constants)
   {
      constants[name] = 0;
   }

   Functions more;

   for (const auto& [name, count] : names.functions)
   {
      if (!FormulaParser::is_function(name))
      {
         more[name] = count;
      }
   }

   return problem_of([&] { FormulaParser::parse(text, names.inputs, constants, "expression", more); });
}

} // namespace expressions
} // namespace jasper::battle_edits
