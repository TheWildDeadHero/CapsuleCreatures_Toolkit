/// @file
/// Reads a text box style: its settings, with what the engine takes for those left out.
#pragma once

#include <array>
#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "assets/boxes/text_window.h"
#include "assets/texts/text_pens.h"
#include "compilers/assets/asset_records.h"
#include "json/value.h"
#include "numbers.h"

namespace jasper::box_style
{

/// @name Keys of a style and its parts
///@{
inline constexpr const char* kPalette = "palette";               ///< Colors of the window or the frame.
inline constexpr const char* kFrameImage = "image";              ///< The frame's picture.
inline constexpr const char* kArrowImage = "arrow_image";        ///< The window's arrow picture.
inline constexpr const char* kEditor = "editor";                 ///< What only editors read.
inline constexpr const char* kPreview = "preview";               ///< The editor's part for the preview.
inline constexpr const char* kFrameEntries = "frame_entries";    ///< Entries of a drawn frame's lines, in the preview.
inline constexpr const char* kColors = "colors";                 ///< The preview's colors.
///@}

/// The entries of a frame's outer and inner line while the style names none.
inline constexpr PairOf<int> kNewEntries = {4, 5};

/// A setting's value: a number, a word, or null when one without a usual value is left out.
json::Value value(const json::Object& style, const std::string& group, const std::string& name);

/// A setting as the engine's number.
int number(const json::Object& style, const std::string& group, const std::string& name);

/// @name A setting of the window or the frame as the engine's number
///@{
int window(const json::Object& style, const std::string& name);
int frame(const json::Object& style, const std::string& name);
///@}

/// The settings of a window's arrow picture, or null.
const json::Object* arrow_image(const json::Object& style);

/// The file of the frame's picture; empty: none.
std::string frame_image(const json::Object& style);

/// The picture an older editor showed for the frame; empty: none.
std::string preview_image(const json::Object& style);

/// The compiled arrow picture, or nothing when there is none or it does not compile.
/// @param folder  the manifest's folder
std::optional<CompiledArrow> compiled_arrow(const json::Object& style, const std::filesystem::path& folder);

/// How its window types and scrolls.
TextWindowSettings settings(const json::Object& style, const std::filesystem::path& folder);

/// What the editor keeps for the style's preview.
const json::Object& preview(const json::Object& style);

/// @name Colors stored for entries 1 to 15, or nothing
///@{
std::optional<std::vector<std::string>> palette(const json::Object& style);
std::optional<std::vector<std::string>> frame_palette(const json::Object& style);
///@}

/// The colors the window is drawn with.
TextPens pens(const json::Object& style);

/// The colors the frame is drawn with: its own, or the window's.
TextPens frame_pens(const json::Object& style);

/// The entries of a drawn frame's outer and inner line.
PairOf<int> frame_entries(const json::Object& style);

/// A color written with or without its "#", or a refusal.
Rgb parse_color(const std::string& text);

} // namespace jasper::box_style
