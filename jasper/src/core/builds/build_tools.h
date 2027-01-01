/// @file
/// Finds the programs a build needs, and the emulators that start its result.
#pragma once

#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "builds/build_target.h"

namespace jasper::builds
{

/// A program and its arguments.
using Command = std::vector<std::string>;

namespace build_tools
{

/// What a build needs in its environment, besides this program's own.
std::map<std::string, std::string> environment();

/// What is missing on this computer to build for a target.
std::vector<std::string> missing(const BuildTarget& target);

/// The command that starts a target's result, without the result's path (empty: it starts itself), or nothing when no
/// emulator was found.
/// @param engine  the engine's folder, beside which emulators may be (empty: none)
std::optional<Command> starter(const BuildTarget& target, const std::filesystem::path& engine);

/// What to do when no emulator was found.
std::string emulator_advice(const BuildTarget& target);

/// The command of an emulator the user picked; a Windows program runs in Wine.
Command command_of(const std::filesystem::path& program);

} // namespace build_tools

} // namespace jasper::builds
