/// @file
/// See image_bitmap.h.
#include "maps/image_bitmap.h"

namespace jasper::app
{

std::unique_ptr<BBitmap> to_bitmap(const PixelImage& image)
{
   auto bitmap = std::make_unique<BBitmap>(BRect(0, 0, image.w - 1, image.h - 1), B_RGBA32);

   if (bitmap->InitCheck() != B_OK)
   {
      return nullptr;
   }

   const uint8_t* source = image.rgba.data();
   auto* rows = static_cast<uint8_t*>(bitmap->Bits());

   for (int y = 0; y < image.h; y++)
   {
      uint8_t* pixel = rows + y * bitmap->BytesPerRow();

      for (int x = 0; x < image.w; x++)
      {
         // B_RGBA32 has blue first, where the core's images have red.
         pixel[0] = source[PixelImage::kBlue];
         pixel[PixelImage::kGreen] = source[PixelImage::kGreen];
         pixel[PixelImage::kBlue] = source[0];
         pixel[PixelImage::kAlpha] = source[PixelImage::kAlpha];
         pixel += PixelImage::kPixelBytes;
         source += PixelImage::kPixelBytes;
      }
   }

   return bitmap;
}

std::optional<PixelImage> to_pixels(const BBitmap& bitmap)
{
   BBitmap converted(bitmap.Bounds(), B_RGBA32);

   if (converted.InitCheck() != B_OK || converted.ImportBits(&bitmap) != B_OK)
   {
      return std::nullopt;
   }

   PixelImage image = PixelImage::blank(bitmap.Bounds().IntegerWidth() + 1, bitmap.Bounds().IntegerHeight() + 1);
   uint8_t* pixel = image.rgba.data();
   const auto* rows = static_cast<const uint8_t*>(converted.Bits());

   for (int y = 0; y < image.h; y++)
   {
      const uint8_t* source = rows + y * converted.BytesPerRow();

      for (int x = 0; x < image.w; x++)
      {
         pixel[0] = source[PixelImage::kBlue];
         pixel[PixelImage::kGreen] = source[PixelImage::kGreen];
         pixel[PixelImage::kBlue] = source[0];
         pixel[PixelImage::kAlpha] = source[PixelImage::kAlpha];
         pixel += PixelImage::kPixelBytes;
         source += PixelImage::kPixelBytes;
      }
   }

   return image;
}

rgb_color to_native(const Tint& tint)
{
   return make_color(tint.color.r, tint.color.g, tint.color.b, tint.alpha);
}

} // namespace jasper::app
