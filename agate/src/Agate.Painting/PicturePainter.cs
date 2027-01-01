using Jade.Core.Compilers;

namespace Agate.Painting;

/// <summary>Paints a panel's picture, enlarged or reduced without smoothing.</summary>
public static class PicturePainter
{
   /// <summary>Side of a square of the checkerboard behind clear pixels.</summary>
   private const int CHECKER = 8;

   private static readonly Rgba checker_light = new(90, 90, 90);
   private static readonly Rgba checker_dark = new(70, 70, 70);

   /// <summary>Paints a picture from the surface's zero point on.</summary>
   /// <param name="surface">Where to paint.</param>
   /// <param name="image">The picture.</param>
   /// <param name="zoom">Screen pixels per pixel of the picture.</param>
   /// <param name="checkered">Whether a checkerboard shows behind clear pixels.</param>
   public static void draw(PixelSurface surface, PixelImage image, double zoom, bool checkered)
   {
      PixelRect covered = surface.part.cut_to(new PixelRect(0, 0, length_of(image.w, zoom), length_of(image.h, zoom)));

      if (checkered)
      {
         draw_checkers(surface, covered);
      }

      for (int y = covered.y; y < covered.bottom; y++)
      {
         int row = Math.Min(image.h - 1, (int)(y / zoom)) * image.w;
         Span<uint> target = surface.row(covered.x, y, covered.w);

         for (int i = 0; i < target.Length; i++)
         {
            int at = (row + Math.Min(image.w - 1, (int)((covered.x + i) / zoom))) * PixelImage.RGBA_BYTES;
            Rgba color = new(image.rgba[at], image.rgba[at + PixelImage.GREEN], image.rgba[at + PixelImage.BLUE],
                             image.rgba[at + PixelImage.ALPHA]);
            target[i] = PixelSurface.blend(target[i], color);
         }
      }
   }

   /// <summary>Screen pixels a length of the picture takes.</summary>
   public static int length_of(int pixels, double zoom) => (int)Math.Round(pixels * zoom);

   /// <summary>Finds where a picture has more than the background that reaches its left and right edges.</summary>
   /// <returns>The first column with something in it, and how many columns it takes; none in an even picture.</returns>
   public static (int left, int width) content_across(PixelImage image)
   {
      int left = 0;

      while (left < image.w && is_same_column(image, left, 0))
      {
         left++;
      }

      int right = image.w;

      while (right > left && is_same_column(image, right - 1, image.w - 1))
      {
         right--;
      }

      return (left, right - left);
   }

   private static bool is_same_column(PixelImage image, int x, int other)
   {
      for (int y = 0; y < image.h; y++)
      {
         int row = y * image.w;
         ReadOnlySpan<byte> pixel = image.rgba.AsSpan((row + x) * PixelImage.RGBA_BYTES, PixelImage.RGBA_BYTES);

         if (!pixel.SequenceEqual(image.rgba.AsSpan((row + other) * PixelImage.RGBA_BYTES, PixelImage.RGBA_BYTES)))
         {
            return false;
         }
      }

      return true;
   }

   private static void draw_checkers(PixelSurface surface, PixelRect area)
   {
      surface.fill(area, checker_dark);

      for (int y = area.y / CHECKER; y * CHECKER < area.bottom; y++)
      {
         for (int x = area.x / CHECKER; x * CHECKER < area.right; x++)
         {
            if ((x + y) % 2 == 0)
            {
               surface.fill(new PixelRect(x * CHECKER, y * CHECKER, CHECKER, CHECKER).cut_to(area), checker_light);
            }
         }
      }
   }
}
