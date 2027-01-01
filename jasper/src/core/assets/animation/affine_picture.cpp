/// @file
/// See affine_picture.h.
#include "assets/animation/affine_picture.h"

#include <cstdlib>

namespace jasper::affine_picture
{

namespace
{

constexpr int kBallSide = 32;
constexpr int kBoxSide = 16;
constexpr int kHalf = 2;

constexpr Rgb kBody = {224, 64, 48};
constexpr Rgb kRing = {112, 32, 24};
constexpr Rgb kMarker = {255, 255, 255};
constexpr Rgb kEdge = {248, 248, 0};

Rgb box_color(int x, int y)
{
   bool is_edge = x == 0 || x == kBoxSide - 1 || y == 0 || y == kBoxSide - 1;
   return is_edge ? kEdge : x < kBoxSide / kHalf ? kBody : kRing;
}

/// A pixel of the ball, or nothing beside it. The marker at its top shows how far it is turned.
std::optional<Rgb> ball_color(int x, int y)
{
   constexpr int kBallRadius = 15;
   constexpr int kRingRadius = 9;
   constexpr int kMarkerRows = 6;
   constexpr int kMarkerHalfWidth = 3;
   int dx = x - kBallSide / kHalf;
   int dy = y - kBallSide / kHalf;
   int distance = dx * dx + dy * dy;

   if (distance >= kBallRadius * kBallRadius)
   {
      return std::nullopt;
   }

   bool is_marker = y <= kMarkerRows && std::abs(dx) <= kMarkerHalfWidth;
   return is_marker ? kMarker : distance > kRingRadius * kRingRadius ? kRing : kBody;
}

} // namespace

const std::vector<std::string>& shapes()
{
   static const std::vector<std::string> kShapes = {kBall, kBox};
   return kShapes;
}

PixelImage draw(const AffineMatrix& matrix, const std::string& shape, bool is_double)
{
   constexpr int kFractionBits = 8;
   bool is_ball = shape == kBall;
   int side = is_ball ? kBallSide : kBoxSide;
   int area = is_double ? side + side : side;
   PixelImage image = PixelImage::blank(area, area);

   for (int row = 0; row < area; row++)
   {
      for (int column = 0; column < area; column++)
      {
         int dx = column - area / kHalf;
         int dy = row - area / kHalf;
         int x = ((matrix.pa * dx + matrix.pb * dy) >> kFractionBits) + side / kHalf;
         int y = ((matrix.pc * dx + matrix.pd * dy) >> kFractionBits) + side / kHalf;

         if (x < 0 || x >= side || y < 0 || y >= side)
         {
            continue;
         }

         if (std::optional<Rgb> color = is_ball ? ball_color(x, y) : box_color(x, y))
         {
            image.set(static_cast<size_t>(row * area + column), *color);
         }
      }
   }

   return image;
}

} // namespace jasper::affine_picture
