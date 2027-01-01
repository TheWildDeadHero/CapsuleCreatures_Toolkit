/// @file
/// Draws a simple sprite the way the console scales and turns it.
#pragma once

#include <string>
#include <vector>

#include "assets/animation/affine_math.h"
#include "compilers/images.h"

namespace jasper::affine_picture
{

/// The sprites offered.
///@{
inline constexpr const char* kBall = "ball";
inline constexpr const char* kBox = "box";
const std::vector<std::string>& shapes();
///@}

/// The sprite drawn with a matrix.
/// @param is_double  whether its area is twice as large, so nothing is cut off
PixelImage draw(const AffineMatrix& matrix, const std::string& shape = kBall, bool is_double = true);

} // namespace jasper::affine_picture
