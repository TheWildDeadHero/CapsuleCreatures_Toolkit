/// @file
/// Brings imported images to the size of a sprite. All math is in whole numbers.
#pragma once

#include <optional>

#include "compilers/colors.h"
#include "compilers/images.h"

namespace jasper::image_fit
{

/// How an image of another size is brought to the wanted one.
enum class Mode
{
   Center,    ///< Placed in the middle, cropped or padded with transparent pixels.
   Nearest,   ///< Scaled to fit by picking pixels.
   Smooth,    ///< Scaled to fit by averaging pixels.
};

/// Which pixels of an imported image are transparent.
enum class Transparency
{
   Alpha,    ///< Those its alpha says.
   Corner,   ///< Those with the top-left pixel's color too.
   Color,    ///< Those with a chosen color too.
};

/// The image mirrored left to right, top to bottom, or both.
PixelImage flip(const PixelImage& image, bool is_horizontal, bool is_vertical);

/// The image in the middle of a canvas; what does not fit is cut off.
PixelImage center(const PixelImage& image, int w, int h);

/// Scales by picking the pixel at each place.
PixelImage scale_nearest(const PixelImage& image, int w, int h);

/// Scales down by averaging, colors weighted by alpha; an enlargement picks pixels.
PixelImage scale_smooth(const PixelImage& image, int w, int h);

/// Brings an image to a size.
PixelImage fit(const PixelImage& image, int w, int h, Mode mode = Mode::Center);

/// Makes an imported image ready: transparency first, then the size.
/// @param color  the color for Transparency::Color, which needs one
PixelImage prepare(const PixelImage& image, int w, int h, Mode mode = Mode::Center,
                   Transparency transparency = Transparency::Alpha, std::optional<Rgb> color = {});

} // namespace jasper::image_fit
