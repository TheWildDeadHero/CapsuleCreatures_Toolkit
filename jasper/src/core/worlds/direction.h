/// @file
/// The four directions, in the engine's order (capsule::field::Direction).
#pragma once

#include <array>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper::direction
{

inline constexpr std::array<std::string_view, 4> kNames = {"down", "up", "left", "right"};

/// The number that stands for none, or any.
inline constexpr int kAny = 4;

/// All names, for messages.
inline constexpr std::string_view kListed = "down, up, left, right";

/// The names as texts, for lists to choose from.
std::vector<std::string> names();

/// A direction's number by its name, or nothing.
std::optional<int> number(std::string_view name);

/// The direction a value names, or nothing.
std::optional<int> read(const json::Value& value);

/// One cell in a direction.
Cell step(int number);

} // namespace jasper::direction
