/// @file
/// Reads the files of a battle: from the disk, or as an editor has them.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "compilers/manifest_sources.h"
#include "json/value.h"

namespace jasper::battles
{

class BattleSource
{
public:
   /// @param sources  files that say something else than on the disk; the text of a .ceffect file is a string
   explicit BattleSource(ManifestSources sources = {});

   /// @return the battle with its structure in one
   json::Object read_battle(const std::filesystem::path& path);

   /// @return what another file holds, without comments
   json::Value read(const std::filesystem::path& path);

   /// @param name  the file as the battle names it, for the messages
   std::string read_effects(const std::filesystem::path& path, const std::string& name, const std::string& where);

   std::vector<std::filesystem::path> files;   ///< Everything that was read.

private:
   ManifestSources sources_;
};

} // namespace jasper::battles
