/// @file
/// Compiles text box styles.
#pragma once

#include <string>
#include <utility>
#include <vector>

#include "compilers/assets/asset_input.h"
#include "compilers/assets/asset_records.h"
#include "compilers/manifests.h"
#include "json/value.h"

namespace jasper::text_boxes
{

/// Pixels across an arrow's picture.
inline constexpr int kArrowWidth = 8;

/// Most rows of an arrow's picture.
inline constexpr int kMaxArrowRows = 255;

/// Pixels per side of a frame's picture: three by three tiles.
inline constexpr int kFramePixels = 24;

/// Most fonts the Font control picks from.
inline constexpr int kMaxFonts = 255;

/// A setting that is a number.
struct NumberSetting
{
   const char* key;
   int lowest;
   int highest;
};

/// A setting that is one of some words.
struct WordSetting
{
   const char* key;
   std::vector<std::pair<const char*, const char*>> words;   ///< Each with the engine's constant.
};

/// The window's numbers.
extern const std::vector<NumberSetting> kWindow;

/// @name The words of the window's typing and speedup, in the engine's order
///@{
extern const std::vector<std::string> kTyping;
extern const std::vector<std::string> kSpeedup;
///@}

/// The frame's numbers.
extern const std::vector<NumberSetting> kFrame;

/// The menu's numbers.
extern const std::vector<NumberSetting> kMenu;

/// The menu's words.
extern const std::vector<WordSetting> kMenuWords;

/// The pad's keys, in the order of their bits.
extern const std::vector<std::string> kPadKeys;

/// The menu's settings in the engine's order.
extern const std::vector<std::string> kMenuOrder;

/// The keys of a text box style.
extern const manifests::Keys kKeys;

/// Compiles a style.
CompiledTextBox compile(const json::Object& asset, AssetInput& input, const std::string& where);

/// Compiles the picture of a window's arrow.
CompiledArrow compile_arrow(const json::Value& value, AssetInput& input, const std::string& where);

} // namespace jasper::text_boxes
