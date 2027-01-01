/// @file
/// Where a node stands in the syntax tree of an owner's logic.
#pragma once

#include <cstddef>
#include <initializer_list>
#include <string>
#include <variant>
#include <vector>

#include "json/value.h"

namespace jasper::battle_edits
{

/// A step into a tree: a key, or a place in a list.
using PathStep = std::variant<std::string, int>;

/// The way from a tree to a node in it.
class NodePath
{
public:
   NodePath() = default;
   NodePath(std::initializer_list<PathStep> steps);
   explicit NodePath(std::vector<PathStep> steps);

   /// Reads a path written by text().
   static NodePath of(const std::string& text);

   /// The path as one text, with '/' between the steps.
   std::string text() const;

   /// The path as a message shows it.
   std::string shown() const;

   const std::vector<PathStep>& steps() const;
   size_t count() const;
   bool empty() const;

   /// The last step, which must be there.
   const PathStep& last() const;

   /// The last step when it is a place in a list, or null.
   const int* place() const;

   /// The path without its last step.
   NodePath parent() const;

   /// The first steps of the path.
   NodePath first(size_t number) const;

   NodePath then(const PathStep& step) const;
   NodePath then(const NodePath& more) const;

   /// Whether the path leads to another one's node or into it.
   bool is_in(const NodePath& other) const;

   bool operator==(const NodePath&) const = default;

private:
   std::vector<PathStep> steps_;
};

/// A step as a message shows it.
std::string shown_step(const PathStep& step);

} // namespace jasper::battle_edits
