/// @file
/// The game's field actions that name an object kind or a map tag of its world.
#pragma once

#include <array>
#include <filesystem>
#include <string>
#include <string_view>
#include <vector>

#include "documents/workspace.h"

namespace jasper::battle_targets
{

/// A world's list whose names field actions may target.
struct List
{
   std::string_view key;      ///< In the world.
   std::string_view target;   ///< What a field action calls one name.
};

inline constexpr std::array<List, 2> kLists = {{{"object_kinds", "object"}, {"map_tags", "tag"}}};

/// The names of each of kLists.
using Names = std::array<std::vector<std::string>, kLists.size()>;

/// The field actions that name an entry of a world's list, such as "field action cut".
/// @param open  the files the pages share, or null
/// @param key   the list; one that is not among kLists has none
std::vector<std::string> users_of(const std::filesystem::path& world, const Workspace* open, std::string_view key,
                                  const std::string& name);

/// The world's lists as its file on disk has them.
Names saved_names(const std::filesystem::path& world);

/// Writes the renames between two saves into the battle data's file. A rename keeps its place in the list, so it is a
/// place whose old name is gone and whose new name is new; adding and removing change the list's length and match
/// nothing.
/// @return the field actions that followed, with both names
std::vector<std::string> follow(const std::filesystem::path& world, const Workspace* open, const Names& before,
                                const Names& after);

} // namespace jasper::battle_targets
