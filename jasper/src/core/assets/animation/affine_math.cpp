/// @file
/// See affine_math.h.
#include "assets/animation/affine_math.h"

#include <array>
#include <cmath>
#include <numbers>

namespace jasper::affine_math
{

namespace
{

constexpr int kSineBits = 14;
constexpr int kQuarterSteps = 64;
constexpr int kQuarterTurn = 0x4000;
constexpr int kHalfTurnQuadrants = 2;
constexpr int kOneSquared = 0x10000;

using QuarterSine = std::array<int, kQuarterSteps + 1>;

/// A quarter of a sine.
QuarterSine make_table()
{
   QuarterSine table{};

   for (int i = 0; i <= kQuarterSteps; i++)
   {
      double angle = std::numbers::pi / kHalfTurnQuadrants * i / kQuarterSteps;
      table[static_cast<size_t>(i)] = static_cast<int>(std::lround((1 << kSineBits) * std::sin(angle)));
   }

   return table;
}

} // namespace

int sine(int angle)
{
   static const QuarterSine kTable = make_table();
   int step = (angle & (kWordValues - 1)) >> kRotationShift;
   int quadrant = step / kQuarterSteps;
   int place = step % kQuarterSteps;
   bool is_falling = quadrant % kHalfTurnQuadrants != 0;
   int value = kTable[static_cast<size_t>(is_falling ? kQuarterSteps - place : place)];
   return quadrant >= kHalfTurnQuadrants ? -value : value;
}

AffineMatrix matrix(int x_inverse, int y_inverse, int angle)
{
   int sin = sine(angle);
   int cos = sine(angle + kQuarterTurn);
   auto scaled = [](int value) { return static_cast<int16_t>(value >> kSineBits); };
   return {scaled(x_inverse * cos), scaled(-x_inverse * sin), scaled(y_inverse * sin), scaled(y_inverse * cos)};
}

int inverse(int scale)
{
   return scale == 0 ? 0 : static_cast<int16_t>(kOneSquared / scale);
}

} // namespace jasper::affine_math
