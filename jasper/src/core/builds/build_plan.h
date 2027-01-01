/// @file
/// How a game is built for one target with the engine.
#pragma once

#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "builds/build_target.h"
#include "builds/build_tools.h"

namespace jasper::builds
{

/// A program run for a build.
struct BuildStep
{
   std::string title;                                     ///< What it does.
   Command command;
   std::filesystem::path folder;                          ///< The folder it runs in.
   std::map<std::string, std::string> environment = {};   ///< What is added to this program's own.
};

struct BuildPlan
{
   /// The start of the names of the programs the engine builds.
   static constexpr const char* kProgramPrefix = "capsule_";

   BuildTarget target;
   std::string name;                    ///< The game's name in the build.
   std::filesystem::path folder;        ///< The build folder.
   std::vector<BuildStep> steps;        ///< What is run, in order.
   std::vector<std::string> problems;   ///< What is missing on this computer.

   /// Plans a build; throws DocumentError when the project has no name.
   /// @param manifest  the game's project manifest
   /// @param engine    the engine's folder (empty: there is none)
   static BuildPlan of(const std::filesystem::path& manifest, const BuildTarget& target, bool is_debug,
                       const std::filesystem::path& engine);

   /// The built program, or nothing when there is none.
   std::optional<std::filesystem::path> output() const;

   /// The step that starts the built program.
   /// @param starter  the command it is given to; empty: it starts itself
   BuildStep start(const Command& starter) const;
};

} // namespace jasper::builds
