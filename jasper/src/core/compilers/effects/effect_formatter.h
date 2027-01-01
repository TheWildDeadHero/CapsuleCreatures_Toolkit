/// @file
/// Writes syntax trees of effect logic as its source.
#pragma once

#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::effects
{

/// The indent of each level.
inline constexpr const char* kSourceIndent = "   ";

/// A whole tree, or a tree that is one owner.
std::string format_logic(const json::Object& tree);

/// A list of statements.
std::string format_body(const json::Array& body);

/// A name in an expression, in quotes when it would read as something else.
std::string format_name(const std::string& name);

/// A name where only names can stand.
std::string format_id(const std::string& name);

/// @param level  how strongly what is around it binds
std::string format_expression(const json::Value& node, int level = 0);

/// @name The first line of a handler or a statement, without its bracket; a damaged one reads "? KIND"
///@{
std::string handler_head(const json::Object& handler);
std::string statement_head(const json::Object& statement);
///@}

/// A point handler from its `when` or bracket on, as a move keeps it.
std::string point_code(const json::Object& handler);

} // namespace jasper::effects
