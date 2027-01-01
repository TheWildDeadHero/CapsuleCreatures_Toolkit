/// @file
/// Draws a text box on the screen as the engine does.
#pragma once

#include <array>
#include <cstdint>
#include <filesystem>
#include <optional>
#include <vector>

#include "assets/boxes/box_settings.h"
#include "compilers/images.h"
#include "json/value.h"

namespace jasper::box_picture
{

/// A cell of a frame.
struct FrameCell
{
   int x;
   int y;
   int part;   ///< Which of its nine parts shows there, row by row.
};

/// A tile's palette entries.
using TilePixels = std::array<uint8_t, Tile::kPixels>;

/// What a window shows.
struct WindowPixels
{
   int w;
   int h;
   const std::vector<uint8_t>& entries;   ///< Palette entries, row by row.
};

/// The cells of a style's frame.
std::vector<FrameCell> frame_cells(const json::Object& style);

/// The pixels of the nine parts of a frame.
/// @param folder  the manifest's folder
std::array<TilePixels, box_limits::kFrameParts> frame_parts(const json::Object& style,
                                                            const std::filesystem::path& folder);

/// The screen with a style's frame and window.
/// @param shown  what the window shows, or nothing
PixelImage draw(const json::Object& style, const std::filesystem::path& folder,
                const std::optional<WindowPixels>& shown = {});

/// The steps of a style's arrow picture side by side, or nothing.
std::optional<PixelImage> arrow_strip(const json::Object& style, const std::filesystem::path& folder);

/// Sets a pixel when it is inside the picture.
void put(PixelImage& image, int x, int y, Rgb color);

} // namespace jasper::box_picture
