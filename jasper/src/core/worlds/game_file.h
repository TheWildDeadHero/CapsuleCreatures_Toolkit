/// @file
/// Finds the world a game names in its project manifest.
#pragma once

#include <filesystem>

namespace jasper::game_file
{

/// The world file to open for a file the user picked: a world itself, or the one a game names.
/// @param path  a world.json, or a game's reference/project.json
std::filesystem::path world_path(const std::filesystem::path& path);

} // namespace jasper::game_file
