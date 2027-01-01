/// @file
/// See formula_parser.h.
#include "compilers/rulesets/formula_parser.h"

#include <algorithm>
#include <charconv>

#include "compilers/manifests.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

/// Functions, each with the number of values it takes.
using Arities = std::vector<std::pair<std::string, int>>;

using manifests::refuse;

const std::vector<std::string> kDoubleOperators = {"<<", ">>", "<=", ">=", "==", "!=", "&&", "||"};

bool is_digit(char letter)
{
   return letter >= '0' && letter <= '9';
}

bool is_name_start(char letter)
{
   return (letter >= 'a' && letter <= 'z') || (letter >= 'A' && letter <= 'Z') || letter == '_';
}

bool is_name_part(char letter)
{
   return is_name_start(letter) || is_digit(letter);
}

size_t end_of(std::string_view text, size_t at, bool (*belongs)(char))
{
   while (at < text.size() && belongs(text[at]))
   {
      at++;
   }

   return at;
}

/// The end of a name: parts joined by points, where a later part may be a number.
size_t name_end(std::string_view text, size_t at)
{
   at = end_of(text, at, is_name_part);

   while (at + 1 < text.size() && text[at] == '.' && is_name_part(text[at + 1]))
   {
      at = end_of(text, at + 1, is_name_start(text[at + 1]) ? is_name_part : is_digit);
   }

   return at;
}

FormulaNode number_node(const std::string& digits)
{
   FormulaNode node = {FormulaNode::Kind::Number, digits, INT64_MAX};
   int64_t value = 0;

   if (std::from_chars(digits.data(), digits.data() + digits.size(), value).ec == std::errc())
   {
      node.value = value;
   }

   return node;
}

/// The character (in UTF-8) at a place.
std::string character_at(std::string_view text, size_t at)
{
   return first_characters(text.substr(at), 1);
}

} // namespace

std::string FormulaToken::shown() const
{
   return kind == Kind::Number ? text : json::repr(text);
}

bool FormulaToken::is_operator(std::string_view op) const
{
   return kind == Kind::Operator && text == op;
}

const std::vector<std::pair<std::string, int>>& FormulaParser::functions()
{
   static const Arities kFunctions = {
      {"min", 2}, {"max", 2}, {"clamp", 3}, {"abs", 1}, {"isqrt", 1}, {"isqrt_ceil", 1}, {"if", 3}};
   return kFunctions;
}

bool FormulaParser::is_function(std::string_view name)
{
   return std::ranges::any_of(functions(), [&](const auto& function) { return function.first == name; });
}

const std::vector<std::string>& FormulaParser::unary_operators()
{
   static const std::vector<std::string> kOperators = {"-", "!", "~"};
   return kOperators;
}

const std::vector<std::vector<std::string>>& FormulaParser::levels()
{
   static const std::vector<std::vector<std::string>> kLevels = {
      {"||"}, {"&&"}, {"==", "!="}, {"<", "<=", ">", ">="}, {"|"}, {"^"}, {"&"}, {"<<", ">>"}, {"+", "-"},
      {"*", "/", "%"}};
   return kLevels;
}

FormulaNode FormulaParser::parse(const json::Value& text, const std::vector<std::string>& names,
                                 const Constants& constants, const std::string& where, const Functions& more)
{
   if (text.text() == nullptr || trimmed(*text.text()).empty())
   {
      refuse(where, ": expression must be a non-empty string");
   }

   return FormulaParser(tokenize(*text.text(), where), names, constants, where, more).parse_all();
}

std::vector<FormulaToken> FormulaParser::tokenize(std::string_view text, const std::string& where)
{
   std::vector<FormulaToken> found;
   size_t at = 0;

   while (true)
   {
      // Spaces beyond the plain ones count too.
      while (at < text.size() && trimmed(character_at(text, at)).empty())
      {
         at += character_at(text, at).size();
      }

      if (at >= text.size())
      {
         return found;
      }

      if (is_digit(text[at]))
      {
         size_t end = end_of(text, at, is_digit);
         std::string digits(text.substr(at, end - at));
         size_t first = std::min(digits.find_first_not_of('0'), digits.size() - 1);
         found.push_back({FormulaToken::Kind::Number, digits.substr(first)});
         at = end;
      }
      else if (is_name_start(text[at]))
      {
         size_t end = name_end(text, at);
         found.push_back({FormulaToken::Kind::Name, std::string(text.substr(at, end - at))});
         at = end;
      }
      else
      {
         auto known = std::ranges::find_if(kDoubleOperators,
                                           [&](const std::string& op) { return text.substr(at).starts_with(op); });
         std::string op = known != kDoubleOperators.end() ? *known : character_at(text, at);

         if (known == kDoubleOperators.end() && kSingleOperators.find(op) == std::string_view::npos)
         {
            refuse(where, ": character ", json::repr(op), " is not allowed");
         }

         at += op.size();
         found.push_back({FormulaToken::Kind::Operator, std::move(op)});
      }
   }
}

FormulaParser::FormulaParser(std::vector<FormulaToken> tokens, const std::vector<std::string>& names,
                             const Constants& constants, const std::string& where, const Functions& more) :
   tokens_(std::move(tokens)), names_(names), constants_(constants), where_(where), more_(more)
{
}

const FormulaToken* FormulaParser::peek() const
{
   return position_ < tokens_.size() ? &tokens_[position_] : nullptr;
}

bool FormulaParser::at_operator(std::string_view op) const
{
   return peek() != nullptr && peek()->is_operator(op);
}

FormulaToken FormulaParser::take(std::string_view op)
{
   const FormulaToken* next = peek();

   if (next == nullptr || (!op.empty() && !next->is_operator(op)))
   {
      refuse(where_, ": expected ", op.empty() ? "a value" : op,
             next != nullptr ? message(", got ", next->shown()) : " at the end");
   }

   position_++;
   return *next;
}

FormulaNode FormulaParser::parse_all()
{
   FormulaNode node = binary(0);

   if (const FormulaToken* rest = peek())
   {
      refuse(where_, ": unexpected ", rest->shown());
   }

   return node;
}

FormulaNode FormulaParser::binary(size_t level)
{
   if (level == levels().size())
   {
      return unary();
   }

   FormulaNode node = binary(level + 1);

   while (peek() != nullptr && peek()->kind == FormulaToken::Kind::Operator &&
          contains(levels()[level], peek()->text))
   {
      std::string op = take().text;
      FormulaNode right = binary(level + 1);
      node = {FormulaNode::Kind::Binary, op, 0, {std::move(node), std::move(right)}};
   }

   return node;
}

FormulaNode FormulaParser::unary()
{
   if (peek() != nullptr && peek()->kind == FormulaToken::Kind::Operator && contains(unary_operators(), peek()->text))
   {
      std::string op = take().text;
      return {FormulaNode::Kind::Unary, op, 0, {unary()}};
   }

   return atom();
}

FormulaNode FormulaParser::atom()
{
   FormulaToken token = take();

   if (token.kind == FormulaToken::Kind::Number)
   {
      return number_node(token.text);
   }

   if (token.is_operator("("))
   {
      FormulaNode node = binary(0);
      take(")");
      return node;
   }

   if (token.kind != FormulaToken::Kind::Name)
   {
      refuse(where_, ": unexpected ", token.shown());
   }

   return at_operator("(") ? call(token.text) : named(token.text);
}

FormulaNode FormulaParser::call(const std::string& name)
{
   auto own = more_.find(name);
   auto built_in = std::ranges::find(functions(), name, &std::pair<std::string, int>::first);

   if (own == more_.end() && built_in == functions().end())
   {
      refuse(where_, ": unknown function ", json::repr(name));
   }

   int count = own != more_.end() ? own->second : built_in->second;
   FormulaNode node = {FormulaNode::Kind::Call, name};

   do
   {
      position_++;
      node.parts.push_back(binary(0));
   } while (at_operator(","));

   take(")");

   if (static_cast<int>(node.parts.size()) != count)
   {
      refuse(where_, ": ", name, "() takes ", count, " argument(s)");
   }

   return node;
}

FormulaNode FormulaParser::named(const std::string& name) const
{
   if (contains(names_, name))
   {
      return {FormulaNode::Kind::Variable, name};
   }

   if (constants_.contains(name))
   {
      return {FormulaNode::Kind::Constant, name};
   }

   std::vector<std::string> sorted = distinct(names_);
   std::ranges::sort(sorted);
   refuse(where_, ": unknown name ", json::repr(name), " (inputs: ", join(sorted, ", "), ")");
}

} // namespace jasper
