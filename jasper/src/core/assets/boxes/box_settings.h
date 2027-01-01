/// @file
/// The settings of text boxes, in the engine's order, and what the console has room for.
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// A setting of a text box's window or frame.
struct BoxSetting
{
   std::string group;                ///< box_settings::kWindow or kFrame.
   std::string name;
   json::Value missing;              ///< Its value when the style leaves it out; null: "left out" means something.
   int lowest;
   int highest;
   std::vector<std::string> words;   ///< The words it is one of; none for a number.
};

namespace box_settings
{

/// @name The groups
///@{
inline constexpr const char* kWindow = "window";
inline constexpr const char* kFrame = "frame";
///@}

/// The engine's number for a window that takes its layer's character block.
inline constexpr int kLayerCharBlock = 0xFF;

/// Every setting, the window's first.
const std::vector<BoxSetting>& all();

/// The setting with a name, or null.
const BoxSetting* find(const std::string& group, const std::string& name);

/// What the engine's header says about each setting of a group.
std::map<std::string, std::string> remarks(const std::filesystem::path& engine, const std::string& group);

} // namespace box_settings

/// What the console has room for.
namespace box_limits
{

inline constexpr int kMaxTiles = 256;          ///< Most tiles of a window.
inline constexpr int kLayers = 4;              ///< Background layers.
inline constexpr int kTile = 8;                ///< Pixels per side of a tile.
inline constexpr int kScreenColumns = 30;      ///< Tiles across the screen.
inline constexpr int kScreenRows = 20;         ///< Tiles down the screen.
inline constexpr int kMapCells = 32;           ///< Cells per side of a layer's map.
inline constexpr int kBanks = 16;              ///< Palette banks a map cell can name.
inline constexpr int kLastTile = 0x3FF;        ///< The last tile a map cell can name.
inline constexpr int kFrameColumns = 3;        ///< Parts across a frame.
inline constexpr int kFrameParts = 9;          ///< Parts of a frame.

} // namespace box_limits

} // namespace jasper
