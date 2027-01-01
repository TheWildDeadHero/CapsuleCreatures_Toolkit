/// @file
/// Draws the shapes a manifest lists instead of an image file.
#pragma once

#include <string>

#include "compilers/images.h"
#include "json/value.h"

namespace jasper
{

/// An indexed image that shapes are drawn into, each over the ones before. A pixel is inside a curved shape when its
/// centre is.
class ShapeCanvas
{
public:
   /// @param fill  the color of every pixel at first
   ShapeCanvas(int w, int h, uint8_t fill = 0);

   /// The picture so far.
   const IndexedImage& image() const;

   /// Draws one shape.
   /// @param value        the shape object
   /// @param color_count  colors of the palette, for checks
   /// @param where        location for messages
   void draw(const json::Value& value, int color_count, const std::string& where);

private:
   class Shape;

   void put(int x, int y, uint8_t color);
   void draw_area(const Shape& shape);
   void draw_dots(const Shape& shape, int left, int top, int w, int h);
   void draw_ellipse(const Shape& shape);
   void draw_polygon(const Shape& shape);

   IndexedImage image_;
};

} // namespace jasper
