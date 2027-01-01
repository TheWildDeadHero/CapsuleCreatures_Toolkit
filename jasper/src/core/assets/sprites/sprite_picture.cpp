/// @file
/// See sprite_picture.h.
#include "assets/sprites/sprite_picture.h"

#include "assets/images/image_fit.h"
#include "compilers/assets/tile_packing.h"
#include "compilers/colors.h"

namespace jasper::sprite_picture
{

IndexedImage frame_pixels(const CompiledSprite& sprite, size_t frame)
{
   constexpr int kBitsPerPixel = 4;
   constexpr uint32_t kPixelMask = 0xF;
   int tiles_across = sprite.w / Tile::kSize;
   size_t first = frame * static_cast<size_t>(tiles_across * (sprite.h / Tile::kSize)) * tile_packing::kWords4bpp;
   IndexedImage image = {sprite.w, sprite.h, {}};
   image.indices.reserve(static_cast<size_t>(sprite.w * sprite.h));

   for (int y = 0; y < sprite.h; y++)
   {
      for (int x = 0; x < sprite.w; x++)
      {
         auto tile = static_cast<size_t>(y / Tile::kSize * tiles_across + x / Tile::kSize);
         uint32_t row = sprite.tiles[first + tile * tile_packing::kWords4bpp + static_cast<size_t>(y % Tile::kSize)];
         image.indices.push_back(static_cast<uint8_t>(row >> (kBitsPerPixel * (x % Tile::kSize)) & kPixelMask));
      }
   }

   return image;
}

PixelImage frame_image(const CompiledSprite& sprite, size_t frame, int flips)
{
   IndexedImage pixels = frame_pixels(sprite, frame);
   PixelImage picture = PixelImage::blank(sprite.w, sprite.h);

   for (size_t i = 0; i < pixels.indices.size(); i++)
   {
      if (size_t entry = pixels.indices[i]; entry > 0)
      {
         picture.set(i, Color5::from_bgr555(entry < sprite.palette.size() ? sprite.palette[entry] : 0).expanded());
      }
   }

   return flips == 0 ? picture : image_fit::flip(picture, (flips & kFlipHorizontal) != 0, (flips & kFlipVertical) != 0);
}

} // namespace jasper::sprite_picture
