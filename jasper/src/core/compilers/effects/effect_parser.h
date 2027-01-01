/// @file
/// Reads effect logic into its syntax tree.
#pragma once

#include <string>

#include "compilers/effects/effect_tree.h"
#include "json/value.h"

namespace jasper::effects
{

/// What a tree says it is.
inline constexpr const char* kTreeSchema = "capsule.effect-ast/1";

/// A tree, and where its nodes stand.
struct ParsedLogic
{
   json::Value tree;
   Positions positions;
};

/// @name Reading; they throw EffectError
///@{
/// A whole source: owners with their handlers.
/// @param file  its name, for messages
ParsedLogic parse_logic(const std::string& text, const std::string& file = "");

/// The tree of a whole source.
json::Value parse_tree(const std::string& text, const std::string& file = "");

json::Value parse_expression(const std::string& text);
json::Value parse_statement(const std::string& text);
///@}

} // namespace jasper::effects
