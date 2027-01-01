/// @file
/// Simple shapes and letters for the editor's own pictures, such as timelines. What is outside a picture is left out.
#pragma once

#include <optional>
#include <string>

#include "assets/texts/screen_picture.h"
#include "compilers/colors.h"
#include "compilers/images.h"

namespace jasper::pixel_drawing
{

/// A rectangle in pixels.
struct Area
{
   int left;
   int top;
   int w;
   int h;
};

void fill(PixelImage& image, const Area& area, Rgb color);

/// Draws the edge of a rectangle.
void frame(PixelImage& image, const Area& area, Rgb color);

/// Draws a line from one pixel to another.
void line(PixelImage& image, int from_x, int from_y, int to_x, int to_y, Rgb color);

/// Writes a line of text with an 8 x 8 font; letters it lacks stay empty.
/// @param end  where it is cut off, or nothing for the picture's edge
void write(PixelImage& image, const PageFont& font, int left, int top, const std::string& text, Rgb color,
           std::optional<int> end = {});

} // namespace jasper::pixel_drawing
