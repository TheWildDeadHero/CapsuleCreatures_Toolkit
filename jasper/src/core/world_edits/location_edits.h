/// @file
/// Changes of the world's locations, their name banners and previews, and the default transition of warps. Functions
/// that take a manifest belong inside its document's edit(); those that take the world make their own undo step,
/// across the maps that follow.
#pragma once

#include <array>
#include <filesystem>
#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "game_text/code_page.h"
#include "json/value.h"

namespace jasper
{

class World;

namespace location_edits
{

/// @name The world's keys
///@{
inline constexpr const char* kTransition = "transition";
inline constexpr const char* kStyles = "banner_styles";
inline constexpr const char* kLocations = "locations";
///@}

/// A style's colors.
inline constexpr std::array<const char*, 4> kColors = {"ink", "shadow", "fill", "border"};

/// @name When a preview shows: on every visit (the default), or on the first
///@{
inline constexpr const char* kAlways = "always";
inline constexpr const char* kFirst = "first";
///@}

inline constexpr int kMaxFrames = 65535;   ///< How long a banner stays, in frames.
inline constexpr int kMaxSlide = 64;       ///< The frames it slides in.

/// What a style without a key uses.
const json::Object& style_defaults();

/// @name Reading
///@{
std::string transition(const json::Object& world);

/// The banner styles by name.
json::Object styles(const json::Object& world);

/// The locations by key.
json::Object locations(const json::Object& world);

/// A location's preview entries.
json::Array sequences(const json::Object& world, const std::string& key);

/// The location a map names, or empty; a map that cannot be read names none.
std::string location_of(World& world, const std::string& map);

/// The names a condition list holds: a list, or one name.
std::vector<std::string> conditions(const json::Value& value);

/// The names the world knows as encounter conditions.
std::vector<std::string> known_conditions(const json::Object& world);

/// @name One line about each
///@{
std::string describe_style(const json::Value& style);
std::string describe_sequence(const json::Value& entry);
std::string describe(const json::Value& location);
///@}
///@}

/// Sets the transition of warps that name none; nothing: the default.
void set_transition(json::Object& world, const std::optional<std::string>& name);

/// @name Banner styles
/// Fields set to null are taken away, so their defaults apply.
///@{
void add_style(json::Object& world, const std::string& name, const json::Object& fields = {});
void set_style(json::Object& world, const std::string& name, const json::Object& fields);

/// Renames a style; the locations with it follow.
void rename_style(json::Object& world, const std::string& old_name, const std::string& name);

/// Removes a style no location uses.
void remove_style(json::Object& world, const std::string& name);
///@}

/// @name Locations
///@{
void add(json::Object& world, const std::string& key, const std::string& name,
         const std::optional<std::string>& banner);
void set_name(json::Object& world, const std::string& key, const std::string& name);

/// Gives a location a banner style, or none.
void set_banner(json::Object& world, const std::string& key, const std::optional<std::string>& banner);

/// Renames a location; the maps in it and the levels of the worlds tree that name it follow, in one undo step.
void rename(World& world, const std::string& old_key, const std::string& key);

/// Removes a location; the maps in it are in none afterwards, in one undo step.
void remove(World& world, const std::string& key);

/// Puts a map in a location, or in none.
void set_location(json::Object& map, const json::Object& world, const std::optional<std::string>& key);
///@}

/// @name Previews
///@{

/// Sets when a location's preview shows; nothing takes the preview away.
void set_preview(json::Object& world, const std::string& key, const std::optional<std::string>& show);

/// Adds a preview sequence; the location gets a preview when it had none.
void add_sequence(json::Object& world, const std::string& key, const std::string& file,
                  const std::vector<std::string>& when = {});

/// Changes a preview entry's file, its conditions, or both; nothing keeps one.
void set_sequence(json::Object& world, const std::string& key, int index, const std::optional<std::string>& file,
                  const std::optional<std::vector<std::string>>& when);

/// Removes a preview entry; the preview goes with its last one.
void remove_sequence(json::Object& world, const std::string& key, int index);
///@}

/// What the build would refuse ("error: ..."), locations without maps, and maps in none ("info: ...").
/// @param page  gives the game's code page; it throws when the engine is not found
std::vector<std::string> problems(World& world, const std::function<CodePage()>& page);

} // namespace location_edits

} // namespace jasper
