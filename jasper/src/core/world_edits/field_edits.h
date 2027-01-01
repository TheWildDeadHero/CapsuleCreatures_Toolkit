/// @file
/// Changes of what field actions, dark maps, the flight menu and warps' fades use: the world's object kinds, map tags,
/// map kinds, darkness levels, fade rules and flight points, and what each map says of them.
///
/// Functions that take the manifests belong inside the changed document's edit(); rename() makes its own undo step,
/// across the maps that follow.
#pragma once

#include <array>
#include <optional>
#include <string>
#include <vector>

#include "compilers/world_places.h"
#include "compilers/world_rules.h"
#include "json/value.h"

namespace jasper
{

class World;

namespace field_edits
{

/// @name The world's lists of names
///@{
inline constexpr const char* kObjectKinds = "object_kinds";
inline constexpr const char* kMapTags = "map_tags";
inline constexpr const char* kMapKinds = "map_kinds";
///@}

inline constexpr const char* kLevels = "darkness_levels";
inline constexpr const char* kFades = "fade_rules";
inline constexpr const char* kFlights = "flight_points";

inline constexpr std::array<const char*, 2> kLevelFields = {"lit", "brightness"};

/// A fade rule's keys: the kinds of the maps left and entered, then the colors of the fades.
inline constexpr std::array<const char*, 4> kFadeFields = {"from", "to", "out", "in"};
inline constexpr size_t kFadeSides = 2;   ///< How many of them are kinds.

/// What the engine says about the world's lists, or nothing.
std::optional<std::string> problem(const json::Object& world);

/// @name Lists of names, by their key
///@{

/// The names of a list; none when it is damaged.
std::vector<std::string> names(const json::Object& world, const std::string& key);

void add(json::Object& world, const std::string& key, const std::string& name);

/// What uses a name.
std::vector<std::string> users_of(World& world, const std::string& key, const std::string& name);

/// Removes a name nothing uses. Inside the world document's edit().
void remove(World& world, const std::string& key, const std::string& name);

/// Renames a name; the maps and rules that use it follow. The battle data's field actions follow when the world is
/// saved.
void rename(World& world, const std::string& key, const std::string& old_name, const std::string& name);
///@}

/// @name A map
///@{
int64_t darkness(const json::Object& map);
std::vector<std::string> tags(const json::Object& map);
bool is_escape_point(const json::Object& map);
std::string kind(const json::Object& map);   ///< Empty: none.

/// Sets how dark a map is on entering it (0: lit).
void set_darkness(json::Object& map, const json::Object& world, int64_t level);
void set_tags(json::Object& map, const json::Object& world, const std::vector<std::string>& tags);
void set_escape_point(json::Object& map, const json::Object& world, bool is_one);

/// Sets the kind the fade rules know a map by (empty: none).
void set_kind(json::Object& map, const json::Object& world, const std::string& kind);
///@}

/// @name Darkness levels, counted from 1
///@{

/// The world's levels, the engine's when it states none; none when they are damaged.
std::vector<DarknessLevel> levels(const json::Object& world);

/// Adds a level after the others: the darkest.
void add_level(json::Object& world, const DarknessLevel& level);
void set_level(json::Object& world, int level, const std::string& field, int value);

/// Removes the darkest level, unless a map is that dark. Inside the world document's edit().
void remove_level(World& world);
///@}

/// @name Fade rules, counted from 0
///@{
std::vector<const json::Object*> fades(const json::Object& world);

/// Adds a rule at the end: any map to any map, white both ways, as a black one would change nothing.
void add_fade(json::Object& world);

/// Sets a kind (empty: any map) or a color (empty: black) of a rule. What equals the default isn't written.
void set_fade(json::Object& world, int index, const std::string& key, const std::string& value);
void remove_fade(json::Object& world, int index);

/// Moves a rule: the first that matches wins.
/// @return where it is now
int move_fade(json::Object& world, int index, int step);
///@}

/// @name Flight points
///@{

/// The world's flight points; none when they are damaged.
std::vector<FlightPoint> flights(const json::Object& world);
void add_flight(json::Object& world, const std::string& name, const std::string& map, Cell cell);

/// Changes a field of a flight point. A label like its name and the default facing aren't written.
void set_flight(json::Object& world, const std::string& name, const std::string& field, const json::Value& value);
void remove_flight(json::Object& world, const std::string& name);
///@}

} // namespace field_edits

} // namespace jasper
