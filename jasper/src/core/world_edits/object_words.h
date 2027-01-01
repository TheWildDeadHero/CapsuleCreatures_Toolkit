/// @file
/// Says what map objects and their pages are, and what is wrong with them.
#pragma once

#include <optional>
#include <set>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

class World;

namespace object_words
{

std::string describe(const json::Object& object);
std::string describe_page(const json::Object& page);

/// The sprites of the game's assets, with their names in capitals, or nothing when it has no assets that can be read.
std::optional<std::set<std::string>> sprites(const World& world);

/// What the build would refuse, and objects that won't be seen or can't be reached.
/// @param error    what the event compiler refuses, or nothing
/// @param sprites  what sprites() gave
/// @param maps     the maps looked at
std::vector<std::string> problems(World& world, const std::optional<std::string>& error,
                                  const std::optional<std::set<std::string>>& sprites,
                                  const std::vector<std::string>& maps);

} // namespace object_words

} // namespace jasper
