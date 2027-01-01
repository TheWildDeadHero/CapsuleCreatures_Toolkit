/// @file
/// Compiles a tileset manifest (capsule.tileset/2): draws its sheets, resolves its metatiles and tile animations, and
/// refuses what the engine's map compiler refuses.
#pragma once

#include <filesystem>
#include <string>

#include "compilers/images.h"
#include "compilers/tileset.h"
#include "json/value.h"

namespace jasper::tileset_compiler
{

/// Compiles a tileset; throws ManifestError when the manifest breaks a rule.
/// @param name     its name in the world
/// @param path     its manifest file (image paths are relative to it)
/// @param source   the manifest
/// @param pending  imported images that no file holds yet
Tileset compile(const std::string& name, const std::filesystem::path& path, const json::Object& source,
                const PendingImages& pending = {});

} // namespace jasper::tileset_compiler
