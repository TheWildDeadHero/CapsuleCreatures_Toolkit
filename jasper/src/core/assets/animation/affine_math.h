/// @file
/// The engine's sine table and the matrices made of it.
#pragma once

#include <cstdint>

namespace jasper
{

/// A matrix of the console's turned and scaled layers and sprites, in 256ths.
struct AffineMatrix
{
   int16_t pa;
   int16_t pb;
   int16_t pc;
   int16_t pd;

   bool operator==(const AffineMatrix&) const = default;
};

namespace affine_math
{

/// Scale 1.0.
inline constexpr int kScaleOne = 0x100;

/// Bits of a turn's low byte, which the steps of an animation leave out.
inline constexpr int kRotationShift = 8;

/// Different values of 16 bits; also a whole turn.
inline constexpr int kWordValues = 0x10000;

/// The sine of an angle (65536 is a turn), in 16384ths.
int sine(int angle);

/// The matrix for two inverse scales and an angle.
AffineMatrix matrix(int x_inverse, int y_inverse, int angle);

/// One over a scale; a scale of 0 gives 0.
int inverse(int scale);

} // namespace affine_math

} // namespace jasper
