/// @file
/// The build types: what a build makes, and whether the game starts after it.
#pragma once

#include <array>
#include <string>

namespace jasper::builds
{

/// An entry of the list of build types.
struct BuildType
{
   const char* id;             ///< Its name in the settings.
   const char* title;          ///< What the list and messages call it.
   const char* tip;            ///< What it does.
   bool is_debug;              ///< Whether it makes the debug preset, and not the release preset.
   bool starts_game;           ///< Whether it starts the result.
   bool takes_all_targets;     ///< Whether it can be made for all targets at once.
};

/// Makes the debug preset.
inline constexpr BuildType kBuildOnly = {.id = "build", .title = "Build", .tip = "Build the debug preset",
                                         .is_debug = true, .starts_game = false, .takes_all_targets = false};

/// Makes the release preset, for one target or all.
inline constexpr BuildType kReleaseBuild = {.id = "release", .title = "Release build",
                                            .tip = "Build the release preset", .is_debug = false,
                                            .starts_game = false, .takes_all_targets = true};

/// Makes the debug preset, then starts the game.
inline constexpr BuildType kBuildAndTest = {.id = "test", .title = "Build and test",
                                            .tip = "Build the debug preset and start it", .is_debug = true,
                                            .starts_game = true, .takes_all_targets = false};

/// Every build type in the order of the list; the first is the default.
inline constexpr std::array kBuildTypes = {kBuildOnly, kReleaseBuild, kBuildAndTest};

} // namespace jasper::builds
