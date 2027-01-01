/// @file
/// Chooses palettes for images and maps images onto them, as the engine's compiler does.
#pragma once

#include <vector>

#include "compilers/colors.h"
#include "compilers/images.h"

namespace jasper::quantizer
{

/// A palette for some images: their exact colors in order of first use when few enough, otherwise a median-cut
/// reduction weighted by pixel count.
std::vector<Color5> make_palette(const std::vector<const PixelImage*>& images);

/// Maps an image onto a palette: index 0 where it is transparent, else the closest entry.
IndexedImage index_image(const PixelImage& image, const std::vector<Color5>& palette);

} // namespace jasper::quantizer
