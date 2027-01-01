/// @file
/// Reads the expressions of rulesets: whole numbers, names, C's operators and functions.
#pragma once

#include <functional>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "json/value.h"

namespace jasper
{

/// Functions with their number of arguments.
using Functions = std::map<std::string, int>;

/// A token of a formula.
struct FormulaToken
{
   enum class Kind
   {
      Number,
      Name,
      Operator,
   };

   Kind kind;
   std::string text;

   /// The token as a message shows it.
   std::string shown() const;

   bool is_operator(std::string_view op) const;
};

class FormulaParser
{
public:
   /// Operators of one character.
   static constexpr std::string_view kSingleOperators = "+-*/%()<>!,&|^~";

   /// The functions every expression has, with their number of arguments.
   static const std::vector<std::pair<std::string, int>>& functions();
   static bool is_function(std::string_view name);

   /// Operators before a value.
   static const std::vector<std::string>& unary_operators();

   /// Operators between values, the loosest first.
   static const std::vector<std::vector<std::string>>& levels();

   /// Reads an expression; throws ManifestError.
   /// @param text       the expression; anything but text is refused
   /// @param names      the inputs and variables it may read
   /// @param constants  the constants it may read
   /// @param where      where it stands
   /// @param more       further functions
   static FormulaNode parse(const json::Value& text, const std::vector<std::string>& names,
                            const Constants& constants, const std::string& where, const Functions& more = {});

   /// Splits an expression into tokens.
   static std::vector<FormulaToken> tokenize(std::string_view text, const std::string& where);

private:
   FormulaParser(std::vector<FormulaToken> tokens, const std::vector<std::string>& names, const Constants& constants,
                 const std::string& where, const Functions& more);

   const FormulaToken* peek() const;
   bool at_operator(std::string_view op) const;

   /// Takes the next token, which must be an operator when one is given.
   FormulaToken take(std::string_view op = {});
   FormulaNode parse_all();

   /// Reads operators of a level and those that bind tighter.
   FormulaNode binary(size_t level);
   FormulaNode unary();
   FormulaNode atom();
   FormulaNode call(const std::string& name);
   FormulaNode named(const std::string& name) const;

   std::vector<FormulaToken> tokens_;
   size_t position_ = 0;
   const std::vector<std::string>& names_;
   const Constants& constants_;
   const std::string& where_;
   const Functions& more_;
};

/// The names of a set of ranges or constants.
template <typename T>
std::vector<std::string> names_of(const std::map<std::string, T>& entries)
{
   std::vector<std::string> names;

   for (const auto& [name, value] : entries)
   {
      names.push_back(name);
   }

   return names;
}

} // namespace jasper
