/// @file
/// Reads a battle manifest: its content (battle.json) and the structure manifest it names, as one object (the engine's
/// tools/battlec/manifest.py).
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "compilers/manifest_sources.h"
#include "json/value.h"

namespace jasper::battle_manifest
{

inline constexpr const char* kSchema = "capsule.battle/1";                ///< Of the content manifest.
inline constexpr const char* kStructureSchema = "capsule.structure/1";    ///< Of the structure manifest.
inline constexpr const char* kStructureKey = "structure";                 ///< Names the structure manifest.

/// Keys of the structure manifest besides its schema.
const std::vector<std::string>& structure_keys();

/// Keys of the content manifest.
const std::vector<std::string>& content_keys();

/// The lists whose entries may carry connector blocks.
const std::vector<std::string>& extended_lists();

/// A copy of a battle manifest without its plugins' connector blocks.
json::Object without_extensions(const json::Object& battle);

/// @return what a file of a battle holds, without comments
json::Value load(const std::filesystem::path& path, const ManifestSources& sources);

/// @param path  the content manifest's place
/// @return the place of the structure manifest it names
std::filesystem::path structure_path(const json::Object& battle, const std::filesystem::path& path);

/// The two manifests as one object, without connector blocks; throws ManifestError.
json::Object read(const std::filesystem::path& path, const ManifestSources& sources);

} // namespace jasper::battle_manifest
