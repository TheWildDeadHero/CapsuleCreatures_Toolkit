/// @file
/// Changes of a tileset's tile animations. Functions that change one belong inside its document's edit(). An animation
/// is addressed by its place in the list.
#pragma once

#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper::tile_animations
{

using Fields = std::vector<std::pair<std::string, json::Value>>;

/// The key that names an animation's first tile: "tiles" (a sheet's), or "at" in a fixed tileset (one of its place).
std::string_view tile_key(const json::Object& tileset);

std::vector<const json::Object*> all(const json::Object& tileset);

/// Screen frames per frame of an animation: its own, or the default.
json::Value period_of(const json::Object& animation);

/// Adds an animation of one tile; its first tile is a sheet's, or the place's first one in a fixed tileset.
/// @param frames  the sheet with its frames
void add(json::Object& tileset, const std::string& name, const std::string& frames, const std::string& first);

/// Changes fields of an animation; a null one is removed, and so are values the compiler takes anyway.
void set(json::Object& tileset, int index, const Fields& fields);
void remove(json::Object& tileset, int index);

/// @name Targets: the places that show an animation's frames
///@{
std::vector<const json::Object*> targets_of(const json::Object& animation);

/// Gives an animation a list of targets.
void set_targets(json::Object& tileset, int index, const std::vector<json::Object>& targets);

/// Goes back to an animation of one tile range, its first target's.
void drop_targets(json::Object& tileset, int index);

/// Turns an animation's own first tile and phase into its first target.
void use_targets(json::Object& tileset, int index);

/// Adds a target after the others.
void add_target(json::Object& tileset, int index, const json::Value& first);
void remove_target(json::Object& tileset, int index, int target);

/// The tiles right after an animation's last target, for a new one.
json::Value next_range(const json::Object& tileset, const json::Object& animation);
///@}

} // namespace jasper::tile_animations
