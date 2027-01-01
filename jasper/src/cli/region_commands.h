/// @file
/// The "regions" commands: the worlds tree of a world and the rules each level gives its maps. They take the arguments
/// of the Python editor's `capsule-studio regions` and print the same lines.
#pragma once

#include <string>
#include <vector>

namespace jasper::region_commands
{

/// What the commands are, one per line.
extern const char* const kUsage;

/// Runs a command.
/// @param arguments  the words after "regions"
/// @return whether the command was understood; a refused one throws StudioError
bool run(const std::vector<std::string>& arguments);

} // namespace jasper::region_commands
