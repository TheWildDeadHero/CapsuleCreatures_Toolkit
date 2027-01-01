/// @file
/// Reading the syntax trees of effect logic. They are JSON objects, as the engine's tools write them, so that logic can
/// also be kept in a manifest; such a tree may be damaged, and then these throw ManifestError.
#pragma once

#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

#include "compilers/effects/effect_error.h"
#include "json/value.h"

namespace jasper::effects
{

/// Where the nodes of a tree stand in their source. A node is known by its place in memory, which the copies of a
/// value share: these are good as long as the tree is kept and not changed.
using Positions = std::unordered_map<const json::Object*, Position>;

/// The source file of some handlers.
using NodeFiles = std::unordered_map<const json::Object*, std::string>;

/// What statements are called.
inline constexpr const char* kStatement = "stmt";
inline constexpr const char* kComment = "comment";

/// @name What a node must have
///@{
const std::string& text_of(const json::Object& node, std::string_view key);
const json::Object& child_of(const json::Object& node, std::string_view key);
const json::Array& list_of(const json::Object& node, std::string_view key);
const json::Value& value_of(const json::Object& node, std::string_view key);
///@}

/// The entry of a list of operands.
const json::Value& operand_of(const json::Array& list, size_t index);

/// Whether a key is set to true.
bool is_set(const json::Object& node, std::string_view key);

/// Whether a key holds what Python takes as true.
bool is_truthy(const json::Object& node, std::string_view key);

/// Whether a node is a statement of a certain kind.
bool is_statement(const json::Object& node, std::string_view kind);

/// A list of statements that may be missing.
std::vector<const json::Object*> statements_in(const json::Array* body);

/// Every statement of a body, with those inside other ones after them.
std::vector<const json::Object*> all_statements(const json::Array* body);

/// The keys a statement keeps inner statements under.
const std::vector<std::string>& body_keys();

} // namespace jasper::effects
