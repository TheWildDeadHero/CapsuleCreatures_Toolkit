/// @file
/// Changes of the world's cell interaction rules: what acting on a cell does when no object and no sign answers. The
/// first rule that holds starts its script. Functions that change one belong inside the world document's edit().
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "json/value.h"
#include "world_edits/world_scripts.h"

namespace jasper::interaction_edits
{

/// @name Keys of a rule
///@{
inline constexpr const char* kBehavior = "behavior";
inline constexpr const char* kScript = "script";
inline constexpr const char* kFacing = "facing";
inline constexpr const char* kVehicle = "vehicle";
inline constexpr const char* kFlag = "flag";
inline constexpr const char* kSameLevel = "same_level";
inline constexpr const char* kAfterActions = "after_actions";
///@}

json::Array rules(const json::Object& world);

/// Adds a rule, last unless a place is given.
void add(json::Object& world, const json::Object& rule, std::optional<int> place = std::nullopt);

/// Changes fields of a rule; null, an empty text or false takes a condition away.
void set(json::Object& world, int index, const json::Object& fields);
void remove(json::Object& world, int index);

/// Moves a rule in the order they are tried.
/// @return its new place
int move(json::Object& world, int index, int delta);

/// What the build refuses, and rules that never run because an earlier one takes every case they cover.
std::vector<std::string> problems(const json::Object& world, const WorldScripts::Names& scripts);

} // namespace jasper::interaction_edits
