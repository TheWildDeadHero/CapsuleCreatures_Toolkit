/// @file
/// Compiles door assets.
#pragma once

#include <string>

#include "compilers/assets/asset_input.h"
#include "compilers/assets/asset_records.h"
#include "compilers/manifests.h"
#include "json/value.h"

namespace jasper::doors
{

/// The frame number that means the closed door.
inline constexpr int kClosed = 0xFF;

/// The manifest's word for it.
inline constexpr const char* kClosedWord = "closed";

/// The word for closing steps that are the opening ones backwards.
inline constexpr const char* kReverse = "reverse";

/// The word for tiles that load at the end of the map's.
inline constexpr const char* kLoadAtEnd = "end";

/// @name What a door shows: its own tiles, or other map entries
///@{
inline constexpr const char* kShowTiles = "tiles";
inline constexpr const char* kShowOverride = "override";
///@}

/// Tiles a map has.
inline constexpr int kMapTiles = 1024;

/// Most metatiles across or down.
inline constexpr int kMaxCells = 4;

/// Most map layers.
inline constexpr int kMaxLayers = 4;

/// The keys of a door.
extern const manifests::Keys kKeys;

CompiledDoor compile(const json::Object& asset, AssetInput& input, const std::string& where);

/// The picture of a door's sheet: an indexed file or shapes.
IndexedImage sheet_picture(const json::Value& value, AssetInput& input, const std::string& where);

} // namespace jasper::doors
