/// @file
/// What a world's encounter tables give, in words and numbers: odds, levels and modifiers as they are typed, how often
/// each entry comes up, the cells of a map that roll them, and what is wrong with them.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper
{

class World;

} // namespace jasper

namespace jasper::encounter_words
{

/// @name Fields as they are shown and typed
///@{

/// Odds with their percentage: "1/10 (10%)".
std::string describe_rate(const json::Value& rate);

/// Odds as they are typed.
std::string rate_text(const json::Value& rate);

/// Levels as they are typed: "5" or "3-5".
std::string levels_text(const json::Value& levels);
json::Value typed_levels(const std::string& text);

/// A weight as it is typed.
json::Value typed_weight(const std::string& text);

/// Modifiers as they are typed: "rain x0, night x2.5".
std::string modifiers_text(const json::Value& modifiers);
json::Value typed_modifiers(const std::string& text);
///@}

/// How often each entry comes up while some conditions hold, 0 to 1.
std::vector<double> shares(const std::vector<json::Object>& entries, const std::set<std::string>& active);

/// @name On the map
///@{

/// The slot of an encounter cell, or nothing when it is none.
std::optional<int> slot_of(std::optional<int64_t> attributes);

/// A map's encounter cells by slot, in the order the map stores them.
std::map<int, std::vector<Cell>> cells(const json::Object& map);

/// The slots a step on a map rolls something in.
std::set<int> rolling_slots(World& world, const std::string& map);

/// A slot's tables with their odds and species.
std::string describe_slot(World& world, const std::string& map, int slot);
///@}

/// @name Problems, each starting with how bad it is
///@{

/// What the engine's encounter compiler refuses, or nothing.
/// @param map  the only map whose tables are checked, or nothing: all
std::optional<std::string> error(World& world, const std::optional<std::string>& map);

/// What is odd about a map's tables, besides what the compiler refuses.
std::vector<std::string> problems(World& world, const std::string& map);

/// The shared tables no map uses.
std::vector<std::string> shared_problems(World& world);
///@}

} // namespace jasper::encounter_words
