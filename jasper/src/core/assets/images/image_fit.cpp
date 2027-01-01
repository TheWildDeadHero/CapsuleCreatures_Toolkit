/// @file
/// See image_fit.h.
#include "assets/images/image_fit.h"

#include <algorithm>
#include <array>
#include <cstdint>

#include "errors.h"

namespace jasper::image_fit
{

namespace
{

/// Added before a division so it rounds to the nearest number.
constexpr int kHalf = 2;

size_t offset_of(const PixelImage& image, int x, int y)
{
   return static_cast<size_t>(y * image.w + x) * PixelImage::kPixelBytes;
}

void copy_pixel(const PixelImage& from, int from_x, int from_y, PixelImage& to, int x, int y)
{
   auto source = from.rgba.begin() + static_cast<ptrdiff_t>(offset_of(from, from_x, from_y));
   std::copy_n(source, PixelImage::kPixelBytes, to.rgba.begin() + static_cast<ptrdiff_t>(offset_of(to, x, y)));
}

/// The source pixels under one scaled pixel, at least one.
struct Covered
{
   int first;
   int end;

   static Covered of(int place, int source, int scaled)
   {
      int first = place * source / scaled;
      return {first, std::max(first + 1, (place + 1) * source / scaled)};
   }
};

void average(const PixelImage& image, Covered columns, Covered rows, uint8_t* pixel)
{
   std::array<int64_t, PixelImage::kPixelBytes> sums = {};
   int64_t& alpha = sums[PixelImage::kAlpha];

   for (int y = rows.first; y < rows.end; y++)
   {
      for (int x = columns.first; x < columns.end; x++)
      {
         const uint8_t* source = image.rgba.data() + offset_of(image, x, y);
         int weight = source[PixelImage::kAlpha];
         alpha += weight;

         for (size_t channel = 0; channel < PixelImage::kAlpha; channel++)
         {
            sums[channel] += source[channel] * weight;
         }
      }
   }

   if (alpha == 0)
   {
      return;
   }

   for (size_t channel = 0; channel < PixelImage::kAlpha; channel++)
   {
      pixel[channel] = static_cast<uint8_t>((sums[channel] + alpha / kHalf) / alpha);
   }

   int64_t count = (columns.end - columns.first) * (rows.end - rows.first);
   pixel[PixelImage::kAlpha] = static_cast<uint8_t>((alpha + count / kHalf) / count);
}

} // namespace

PixelImage flip(const PixelImage& image, bool is_horizontal, bool is_vertical)
{
   PixelImage flipped = PixelImage::blank(image.w, image.h);

   for (int y = 0; y < image.h; y++)
   {
      for (int x = 0; x < image.w; x++)
      {
         copy_pixel(image, is_horizontal ? image.w - 1 - x : x, is_vertical ? image.h - 1 - y : y, flipped, x, y);
      }
   }

   return flipped;
}

PixelImage center(const PixelImage& image, int w, int h)
{
   PixelImage canvas = PixelImage::blank(w, h);

   // Shifting rounds down also when the image is the larger one.
   int left = (w - image.w) >> 1;
   int top = (h - image.h) >> 1;

   for (int y = std::max(0, top); y < std::min(h, top + image.h); y++)
   {
      for (int x = std::max(0, left); x < std::min(w, left + image.w); x++)
      {
         copy_pixel(image, x - left, y - top, canvas, x, y);
      }
   }

   return canvas;
}

PixelImage scale_nearest(const PixelImage& image, int w, int h)
{
   PixelImage scaled = PixelImage::blank(w, h);

   for (int y = 0; y < h; y++)
   {
      for (int x = 0; x < w; x++)
      {
         copy_pixel(image, x * image.w / w, y * image.h / h, scaled, x, y);
      }
   }

   return scaled;
}

PixelImage scale_smooth(const PixelImage& image, int w, int h)
{
   if (w >= image.w && h >= image.h)
   {
      return scale_nearest(image, w, h);
   }

   PixelImage scaled = PixelImage::blank(w, h);

   for (int y = 0; y < h; y++)
   {
      for (int x = 0; x < w; x++)
      {
         average(image, Covered::of(x, image.w, w), Covered::of(y, image.h, h),
                 scaled.rgba.data() + offset_of(scaled, x, y));
      }
   }

   return scaled;
}

PixelImage fit(const PixelImage& image, int w, int h, Mode mode)
{
   if (image.count() == 0)
   {
      return PixelImage::blank(w, h);
   }

   if (image.w == w && image.h == h)
   {
      return image;
   }

   if (mode == Mode::Center)
   {
      return center(image, w, h);
   }

   // The aspect ratios compared without division; the side that does not fill the canvas is rounded.
   bool is_wider = image.w * h > image.h * w;
   int scaled_w = is_wider ? w : std::max(1, (image.w * h + image.h / kHalf) / image.h);
   int scaled_h = is_wider ? std::max(1, (image.h * w + image.w / kHalf) / image.w) : h;
   return center(mode == Mode::Nearest ? scale_nearest(image, scaled_w, scaled_h)
                                       : scale_smooth(image, scaled_w, scaled_h), w, h);
}

PixelImage prepare(const PixelImage& image, int w, int h, Mode mode, Transparency transparency,
                   std::optional<Rgb> color)
{
   PixelImage ready = image;

   if (transparency == Transparency::Color)
   {
      if (!color)
      {
         throw DocumentError("transparency 'color' needs a color");
      }

      ready.key_out(*color);
   }
   else if (transparency == Transparency::Corner && image.count() > 0)
   {
      ready.key_out({image.rgba[0], image.rgba[PixelImage::kGreen], image.rgba[PixelImage::kBlue]});
   }

   return fit(ready, w, h, mode);
}

} // namespace jasper::image_fit
