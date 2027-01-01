/// @file
/// Turns compiled sprite tiles back into pictures.
#pragma once

#include "compilers/assets/asset_records.h"
#include "compilers/images.h"

namespace jasper::sprite_picture
{

/// @name Bits of a step's mirroring
///@{
inline constexpr int kFlipHorizontal = 1;
inline constexpr int kFlipVertical = 2;
///@}

/// A stored frame's palette indices.
IndexedImage frame_pixels(const CompiledSprite& sprite, size_t frame);

/// A stored frame in the sprite's colors.
/// @param flips  its mirroring
PixelImage frame_image(const CompiledSprite& sprite, size_t frame, int flips = 0);

} // namespace jasper::sprite_picture
