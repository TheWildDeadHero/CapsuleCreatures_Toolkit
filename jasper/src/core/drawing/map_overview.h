/// @file
/// Draws a whole map small: a pixel per cell, in the average color of what the cell shows.
#pragma once

#include "compilers/compiled_map.h"
#include "compilers/images.h"

namespace jasper::map_overview
{

PixelImage draw(const CompiledMap& map);

/// Mixes a color into a pixel.
/// @param strength  how much of the color, out of PixelImage::kOpaque
void blend(PixelImage& image, size_t pixel, Rgb color, int strength);

} // namespace jasper::map_overview
