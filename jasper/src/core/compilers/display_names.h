/// @file
/// The names a player sees, and the world's advanced configuration that lets them repeat. By default two levels of one
/// kind may not show the same name.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper::display_names
{

/// The world manifest key of the advanced configuration.
inline constexpr std::string_view kAdvancedKey = "advanced";

/// The setting that lets shown names repeat, the only one there is.
inline constexpr std::string_view kDuplicatesKey = "duplicate_display_names";

/// An owner, as messages call it, and the name it shows.
using Shown = std::pair<std::string, std::string>;

/// Checks a world's advanced configuration and says whether shown names may repeat; throws ManifestError when a setting
/// is unknown or not true or false.
/// @param world  the world manifest, without editor-only data
bool duplicates_allowed(const json::Object& world);

/// Says which two owners are the first to show the same name, or nothing when every name differs.
std::optional<std::string> repeated(const std::vector<Shown>& shown);

} // namespace jasper::display_names
