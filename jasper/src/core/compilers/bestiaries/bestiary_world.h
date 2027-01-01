/// @file
/// The world as a bestiary uses it: its maps, encounters and levels.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "compilers/bestiaries/bestiary_habitat.h"
#include "compilers/bestiaries/bestiary_parts.h"
#include "compilers/encounter_compiler.h"
#include "compilers/manifest_sources.h"
#include "compilers/world_tree.h"
#include "json/value.h"

namespace jasper::bestiaries
{

/// Where areas and dexes are in the worlds tree.
struct Places
{
   std::vector<std::optional<WorldTree::Place>> areas;   ///< Nothing: none of its maps is in the tree.
   std::vector<std::optional<WorldTree::Place>> dexes;   ///< Nothing: it has no scope.
   std::vector<WorldTree::Place> levels;                 ///< Every level of the tree.
};

/// Everything throws ManifestError.
class WorldReader
{
public:
   /// @param sources  must outlive this
   WorldReader(const std::filesystem::path& path, const ManifestSources& sources);

   const std::vector<std::string>& map_names() const;

   /// The battle manifest the world names, or nothing.
   std::optional<std::filesystem::path> battle() const;

   encounter_compiler::Encounters encounters() const;

   /// Finds the areas and dexes in the tree, and gives dexes that list their scope's habitat their entries.
   /// @param habitat  null without one
   /// @return nothing when the world has no tree
   std::optional<Places> places(const std::vector<Area>& areas, std::vector<Dex>& dexes, const Habitat* habitat,
                                const std::string& where) const;

private:
   std::shared_ptr<const WorldTree> tree() const;

   std::filesystem::path path_;
   const ManifestSources& sources_;
   std::string told_;                                  ///< What problems of the world begin with.
   json::Object world_;
   std::vector<std::string> names_;
   std::vector<encounter_compiler::MapFile> maps_;
};

} // namespace jasper::bestiaries
