/// @file
/// The names a bestiary gives scripts and other data, read without the world and the battle.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "compilers/manifest_sources.h"
#include "scripts/script_bestiary.h"

namespace jasper::bestiaries
{

struct Names
{
   /// Reads a bestiary's names; throws ManifestError.
   static Names load(const std::filesystem::path& path, const ManifestSources& sources = {});

   ScriptBestiary scripts;
   std::vector<std::string> tiers;
   std::vector<std::string> tasks;
};

} // namespace jasper::bestiaries
