/// @file
/// The tree of a field profile's frame, or of one of its parts: lists of items, some of which are choices with
/// branches that hold lists again.
///
/// A path names a node: an item's place in the list, then for a node inside a choice the branch's place, then the
/// item's place in that branch, and so on. A path of an even length names a branch, one of an odd length an item.
/// The changes belong inside the profile's Document::edit(); they throw DocumentError when they are refused.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::frame_tree
{

using Path = std::vector<size_t>;

/// A node, with those inside it.
struct Node
{
   Path path;
   std::string label;
   std::vector<Node> nodes;
};

/// The part a change works on by its name; nothing: the frame itself.
using Part = std::optional<std::string>;

/// The nodes of the frame or a part.
std::vector<Node> read(const json::Object& profile, const Part& part);

/// @name The parts
///@{
std::vector<std::string> parts(const json::Object& profile);
void add_part(json::Object& profile, const std::string& name);

/// Removes a part the frame does not run.
void remove_part(json::Object& profile, const std::string& name);
///@}

/// Adds an item: after the item a path names, or at the end of the branch it names (an empty path: of the list).
/// @return the new item's path
Path insert(json::Object& profile, const Part& part, const Path& at, const json::Value& item);

/// A choice with one branch.
json::Object new_choice(const std::string& condition);

/// Adds a branch to a choice, named by its own path or that of one of its branches. It goes before an "else".
/// @param condition  nothing: the "else" branch, which stays last
/// @return the new branch's path
Path add_branch(json::Object& profile, const Part& part, const Path& at, const std::optional<std::string>& condition);

void set_condition(json::Object& profile, const Part& part, const Path& at, const std::string& condition);

/// Removes an item or a branch with what it holds.
void remove(json::Object& profile, const Part& part, const Path& at);

/// Moves an item or a branch one place among those beside it; an "else" stays last.
/// @param step  -1: up, 1: down
/// @return its new path
Path move(json::Object& profile, const Part& part, const Path& at, int step);

} // namespace jasper::frame_tree
