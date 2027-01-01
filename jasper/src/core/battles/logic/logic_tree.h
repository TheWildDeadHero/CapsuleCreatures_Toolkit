/// @file
/// Reads and changes the syntax tree of an owner's logic by the paths of its nodes. Everything throws DocumentError for
/// a path that leads nowhere.
#pragma once

#include <optional>
#include <string>

#include "battles/logic/node_path.h"
#include "json/value.h"

namespace jasper::battle_edits::logic_tree
{

/// The node at a path.
const json::Value& node_at(const json::Object& tree, const NodePath& path);

/// The same, for changing it. An empty path is refused: the tree itself is no value.
json::Value& edit_node_at(json::Object& tree, const NodePath& path);

/// Puts a statement into a block.
/// @param index  its place; nothing puts it at the end
/// @return its place
int insert(json::Object& tree, const NodePath& block, std::optional<int> index, const json::Object& statement);

/// Takes a statement out.
json::Value remove(json::Object& tree, const NodePath& path);

/// Moves a statement within its block.
/// @return whether it could go there
bool move(json::Object& tree, const NodePath& path, int by);

/// Moves a statement to a block, its own or another.
/// @param index  its place among the block's statements before the move; nothing puts it at the end
/// @return its path afterwards
NodePath move_to(json::Object& tree, const NodePath& path, const NodePath& block, std::optional<int> index);

/// Replaces the expression at a path with one written as source; nothing takes an optional one away.
void set_expression(json::Object& tree, const NodePath& path, const std::optional<std::string>& text);

} // namespace jasper::battle_edits::logic_tree
