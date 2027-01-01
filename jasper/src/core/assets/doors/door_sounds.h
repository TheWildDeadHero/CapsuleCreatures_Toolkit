/// @file
/// The sounds a door can name: the manifest's own, and the constants of the game's scripts.
#pragma once

#include <filesystem>
#include <set>
#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

struct DoorSounds
{
   std::set<std::string> keys;
   bool has_scripts;   ///< Whether the game's scripts were found.

   /// Looks them up.
   static DoorSounds of(const Document& manifest);

   /// The worlds near a manifest: the one its game names, or else those in the folders around it.
   static std::vector<std::filesystem::path> worlds_near(const std::filesystem::path& manifest);

   /// What is wrong with a door's sounds.
   std::vector<std::string> problems(const json::Object& door) const;
};

} // namespace jasper
