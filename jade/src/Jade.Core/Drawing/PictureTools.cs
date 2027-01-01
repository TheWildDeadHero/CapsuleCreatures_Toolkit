using Jade.Core.Compilers;
using Jade.Core.Worlds;

namespace Jade.Core.Drawing;

/// <summary>Simple shapes on a picture, for grids, marks and overlays.</summary>
public static class PictureTools
{
   private const int FULL = 255;

   /// <summary>Puts a color over a pixel; pixels outside the picture are left out.</summary>
   /// <param name="image">The picture.</param>
   /// <param name="x">The pixel's column.</param>
   /// <param name="y">Its row.</param>
   /// <param name="color">The color.</param>
   /// <param name="strength">How much of it shows, 0 to 255.</param>
   public static void blend(this PixelImage image, int x, int y, (byte r, byte g, byte b) color, int strength = FULL)
   {
      if (x < 0 || y < 0 || x >= image.w || y >= image.h)
      {
         return;
      }

      int at = (y * image.w + x) * PixelImage.RGBA_BYTES;
      byte mix(int channel, byte wanted) =>
         (byte)((image.rgba[at + channel] * (FULL - strength) + wanted * strength) / FULL);

      if (image.rgba[at + PixelImage.ALPHA] == 0)
      {
         // Nothing is there yet: the color itself, as see-through as asked.
         image.rgba[at] = color.r;
         image.rgba[at + PixelImage.GREEN] = color.g;
         image.rgba[at + PixelImage.BLUE] = color.b;
         image.rgba[at + PixelImage.ALPHA] = (byte)strength;
         return;
      }

      image.rgba[at] = mix(0, color.r);
      image.rgba[at + PixelImage.GREEN] = mix(PixelImage.GREEN, color.g);
      image.rgba[at + PixelImage.BLUE] = mix(PixelImage.BLUE, color.b);
      image.rgba[at + PixelImage.ALPHA] = Math.Max(image.rgba[at + PixelImage.ALPHA], (byte)strength);
   }

   /// <summary>Fills a rectangle.</summary>
   public static void fill(this PixelImage image, CellArea area, (byte r, byte g, byte b) color, int strength = FULL)
   {
      foreach (Cell pixel in area.cells())
      {
         image.blend(pixel.x, pixel.y, color, strength);
      }
   }

   /// <summary>Draws a rectangle's edge, one pixel wide, inside it.</summary>
   public static void outline(this PixelImage image, CellArea area, (byte r, byte g, byte b) color,
                              int strength = FULL)
   {
      foreach (Cell pixel in area.cells().Where(p => p.x == area.x || p.y == area.y || p.x == area.x + area.w - 1 ||
                                                     p.y == area.y + area.h - 1))
      {
         image.blend(pixel.x, pixel.y, color, strength);
      }
   }

   /// <summary>Copies a picture onto another one, leaving what lies under its clear pixels.</summary>
   public static void draw(this PixelImage image, PixelImage picture, int left, int top)
   {
      for (int i = 0; i < picture.count; i++)
      {
         int at = i * PixelImage.RGBA_BYTES;
         byte strength = picture.rgba[at + PixelImage.ALPHA];

         if (strength > 0)
         {
            image.blend(left + i % picture.w, top + i / picture.w,
                        (picture.rgba[at], picture.rgba[at + PixelImage.GREEN], picture.rgba[at + PixelImage.BLUE]),
                        strength);
         }
      }
   }

   /// <summary>A picture enlarged by a whole number.</summary>
   public static PixelImage enlarged(this PixelImage image, int factor)
   {
      PixelImage large = new(image.w * factor, image.h * factor);

      for (int i = 0; i < large.count; i++)
      {
         int source = i / large.w / factor * image.w + i % large.w / factor;
         Array.Copy(image.rgba, source * PixelImage.RGBA_BYTES, large.rgba, i * PixelImage.RGBA_BYTES,
                    PixelImage.RGBA_BYTES);
      }

      return large;
   }
}
