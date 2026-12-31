using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;

namespace Jade.Core.Assets.Sprites;

/// <summary>Turns compiled sprite tiles back into pictures.</summary>
public static class SpritePicture
{
   private const int WORDS_PER_TILE = 8;
   private const int BITS_PER_PIXEL = 4;
   private const int PIXEL_MASK = 0xF;

   /// <summary>A stored frame's palette indices.</summary>
   public static IndexedImage frame_pixels(CompiledSprite sprite, int frame)
   {
      int tiles_across = sprite.w / Tile.SIZE;
      int first = frame * tiles_across * (sprite.h / Tile.SIZE) * WORDS_PER_TILE;
      byte[] pixels = new byte[sprite.w * sprite.h];

      for (int y = 0; y < sprite.h; y++)
      {
         for (int x = 0; x < sprite.w; x++)
         {
            int tile = y / Tile.SIZE * tiles_across + x / Tile.SIZE;
            uint row = sprite.tiles[first + tile * WORDS_PER_TILE + y % Tile.SIZE];
            pixels[y * sprite.w + x] = (byte)(row >> (BITS_PER_PIXEL * (x % Tile.SIZE)) & PIXEL_MASK);
         }
      }

      return new IndexedImage(sprite.w, sprite.h, pixels);
   }

   /// <summary>A stored frame in the sprite's colors.</summary>
   /// <param name="sprite">The sprite.</param>
   /// <param name="frame">The frame.</param>
   /// <param name="flips">1 mirrored left to right, 2 top to bottom, 3 both.</param>
   public static PixelImage frame_image(CompiledSprite sprite, int frame, int flips = 0)
   {
      const int HORIZONTAL = 1;
      const int VERTICAL = 2;
      IndexedImage pixels = frame_pixels(sprite, frame);
      PixelImage picture = new(sprite.w, sprite.h);

      for (int i = 0; i < pixels.indices.Length; i++)
      {
         if (pixels.indices[i] is byte entry and > 0)
         {
            picture.set(i, Color5.from_bgr555(entry < sprite.palette.Length ? sprite.palette[entry] : 0).expanded());
         }
      }

      return flips == 0 ? picture : Images.ImageFit.flip(picture, (flips & HORIZONTAL) != 0, (flips & VERTICAL) != 0);
   }
}
