/// @file
/// The world every new game starts with: one tileset of simple shapes and one small map, so the game builds at once and
/// the map editor has something to paint with.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

namespace jasper
{

class World;

namespace starter_world
{

/// Adds the tileset "basic" and the map "start" to a world that has neither, and starts the world in the middle of the
/// map. The next save writes them.
/// @param engine  the engine's folder: its screen gives the map's size (empty: the usual screen)
/// @return what was made, a line for each
std::vector<std::string> fill(World& world, const std::filesystem::path& engine);

} // namespace starter_world

} // namespace jasper
