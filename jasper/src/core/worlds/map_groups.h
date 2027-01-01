/// @file
/// The world's tree of map groups. A group is addressed by its path, the group names from the top; maps in no group
/// come last.
///
/// Functions that change the world belong inside its document's edit().
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// The names of the groups down to one, from the top (empty: the top level).
using GroupPath = std::vector<std::string>;

/// A node of the world's map tree: a map, or a group with its content.
struct MapNode
{
   std::string name;                ///< The map's or group's name.
   std::optional<GroupPath> path;   ///< A group's path from the top; nothing for a map.
   std::vector<MapNode> children;   ///< A group's subgroups and maps.

   bool is_group() const
   {
      return path.has_value();
   }
};

namespace map_groups
{

/// Deepest nesting the compiler takes.
inline constexpr size_t kMaxDepth = 8;

/// The world's maps as a tree.
std::vector<MapNode> tree(const json::Object& world, const std::vector<std::string>& map_names);

/// The group a map is in, or nothing.
std::optional<GroupPath> group_of(const json::Object& world, const std::string& map_name);

/// Whether there is a group.
bool is_group(const json::Object& world, const GroupPath& path);

/// Adds an empty group.
void add(json::Object& world, const GroupPath& parent, const std::string& name);

/// Renames a group.
void rename(json::Object& world, const GroupPath& path, const std::string& name);

/// Removes a group; its maps and subgroups move up into its parent.
void remove(json::Object& world, const GroupPath& path);

/// Puts a map at the end of a group, or takes it out of every group (an empty path).
void move_map(json::Object& world, const std::string& map_name, const GroupPath& path);

} // namespace map_groups

} // namespace jasper
