/// @file
/// Turns the core's images into Haiku's bitmaps.
#pragma once

#include <memory>
#include <optional>

#include <Bitmap.h>
#include <GraphicsDefs.h>

#include "compilers/images.h"
#include "drawing/map_scene.h"

namespace jasper::app
{

/// A bitmap with an image's pixels, their opacity included. Null when there is no memory for it.
std::unique_ptr<BBitmap> to_bitmap(const PixelImage& image);

/// The pixels of a bitmap of any kind, or nothing when it cannot be converted.
std::optional<PixelImage> to_pixels(const BBitmap& bitmap);

/// A color as Haiku has it, with its opacity.
rgb_color to_native(const Tint& tint);

} // namespace jasper::app
