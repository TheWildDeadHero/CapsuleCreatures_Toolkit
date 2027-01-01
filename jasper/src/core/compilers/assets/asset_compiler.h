/// @file
/// Compiles asset manifests (capsule.assets/1) like the engine's asset_compiler.py.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "compilers/assets/asset_input.h"
#include "compilers/assets/asset_records.h"
#include "compilers/assets/table_text_compiler.h"
#include "json/value.h"

namespace jasper::assets
{

/// The schema of an asset manifest.
inline constexpr const char* kSchema = "capsule.assets/1";

/// What a manifest is compiled with, besides itself.
struct Options
{
   table_texts::Writing writing;             ///< The game's code page and placeholders.
   std::string language = {};                ///< The build's language, or empty for the manifest's.
   const PendingImages* unsaved = nullptr;   ///< Imported pictures no file holds yet, by manifest path.
   FilesRead* files = nullptr;               ///< Gets the files read.
};

/// The kinds of asset, by their manifest names, in the order of the engine's compiler.
const std::vector<std::string>& kinds();

/// Compiles a manifest.
CompiledAssets compile(const json::Object& manifest, const std::filesystem::path& folder, const Options& options);

/// Compiles a sprite in either layout.
/// @param named  the manifest's palettes
CompiledSprite compile_sprite(const json::Object& asset, const json::Object& named, AssetInput& input,
                              const std::string& where);

} // namespace jasper::assets
