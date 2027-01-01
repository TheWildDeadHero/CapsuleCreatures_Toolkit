/// @file
/// The systems a game can be built for on this computer.
#pragma once

#include <string>
#include <vector>

namespace jasper::builds
{

/// What starts a built game.
enum class RunKind
{
   Native,      ///< It starts itself.
   Gba,         ///< A GBA emulator.
   Dreamcast,   ///< A Dreamcast emulator.
};

struct BuildTarget
{
   std::string id;                     ///< The engine's name for it.
   std::string title;                  ///< Its name for the user.
   std::string preset;                 ///< The start of the names of the engine's presets for it.
   RunKind run_kind;
   std::vector<std::string> endings;   ///< Endings the built program's file may have, the best one first.

   /// The targets of this computer, its own first.
   static const std::vector<BuildTarget>& all();

   /// The target with an id, or null.
   static const BuildTarget* find(const std::string& id);

   /// The engine's preset of a build with or without what debugging needs.
   std::string preset_of(bool is_debug) const;
};

} // namespace jasper::builds
