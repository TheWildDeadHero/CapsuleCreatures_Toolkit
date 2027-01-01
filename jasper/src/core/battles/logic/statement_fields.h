/// @file
/// The fields of a statement of effect logic, for forms.
#pragma once

#include <string>
#include <vector>

#include "battles/logic/node_path.h"
#include "json/value.h"

namespace jasper::battle_edits
{

struct StatementField
{
   enum class Kind
   {
      Name,          ///< A name of the logic's own: a variable or a sub.
      Number,
      Flag,
      Choice,        ///< One of some words.
      Subject,
      Side,
      Id,            ///< A name from a list.
      Expression,
      Expressions,   ///< Several with commas between them.
   };

   std::string name;                         ///< The key the tree keeps it under.
   Kind kind;
   bool is_optional = false;
   std::string list = {};                    ///< The list of an Id.
   std::vector<std::string> choices = {};    ///< The words of a Choice.
};

namespace statement_fields
{

/// The keys of the blocks a statement can have.
std::vector<std::string> blocks_of(const json::Object& statement);

std::vector<StatementField> of(const json::Object& statement);

/// What a field holds, as text.
std::string text_of(const json::Object& statement, const StatementField& field);

/// Changes a field of the statement at a path; an empty text takes an optional one away.
void set(json::Object& tree, const NodePath& path, const StatementField& field, const std::string& text);

} // namespace statement_fields

} // namespace jasper::battle_edits
