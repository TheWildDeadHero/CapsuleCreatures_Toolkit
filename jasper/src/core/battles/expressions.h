/// @file
/// The names a battle's expressions can use, and the parts of their texts.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// What an expression can name.
struct ExpressionNames
{
   std::vector<std::string> inputs;
   std::vector<std::string> constants;
   std::vector<std::pair<std::string, int>> functions;   ///< With how many arguments each takes.

   /// Every name once.
   std::vector<std::string> words() const;
};

enum class ExpressionPart
{
   Number,
   Input,
   Field,         ///< A species field.
   Constant,
   Function,
   BitOperator,
   Operator,
   Unknown,
   Invalid,
};

/// A part of an expression's text, in bytes.
struct ExpressionSpan
{
   size_t start;
   size_t end;
   ExpressionPart part;

   bool operator==(const ExpressionSpan&) const = default;
};

namespace expressions
{

/// The operators by how they bind, the loosest first.
std::string precedence();

/// What is wrong with an input's name, or nothing.
std::optional<std::string> name_problem(const std::string& name);

/// The ruleset's constants.
std::vector<std::string> constants(const BattleProject& project);

/// What a formula can name.
ExpressionNames of_formula(const BattleProject& project, const std::string& formula);

/// What a pipeline's step can name. @param before  the step; nothing for one at the end
ExpressionNames of_pipeline(const BattleProject& project, const std::string& pipeline,
                            std::optional<int> before = std::nullopt);

/// The parts of a text. @param names  null: every name is taken for one the engine knows
std::vector<ExpressionSpan> spans(const std::string& text, const ExpressionNames* names = nullptr);

/// What is wrong with an expression, or nothing.
std::optional<std::string> check(const std::string& text, const ExpressionNames& names);

} // namespace expressions
} // namespace jasper::battle_edits
