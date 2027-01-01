using Jade.Core.Battles.Previews;
using Jade.Core.Compilers;

namespace Jade.Core.Pages.Battles;

/// <summary>Draws the screen of a battle format: a box for each battler, a cross for each presenter's stand.</summary>
internal static class StageDrawing
{
   private const int BATTLER_BOX = 64;
   private const int STAND_MARK = 4;

   private static readonly (byte r, byte g, byte b) screen = (0x30, 0x38, 0x4A);
   private static readonly (byte r, byte g, byte b) battler = (0x80, 0x90, 0xB0);
   private static readonly (byte r, byte g, byte b) stand = (0xF0, 0xD0, 0x60);

   /// <summary>The empty stage.</summary>
   public static PixelImage of(IEnumerable<(long x, long y)> layout, IEnumerable<(long x, long y)> stands)
   {
      PixelImage image = new(PresenterPreview.SCREEN_WIDTH, PresenterPreview.SCREEN_HEIGHT);
      fill(image, 0, 0, image.w, image.h, screen, PresenterPreview.OPAQUE);

      foreach ((long x, long y) in layout)
      {
         outline(image, (int)x - (BATTLER_BOX / 2), (int)y - (BATTLER_BOX / 2), BATTLER_BOX);
      }

      foreach ((long x, long y) in stands)
      {
         fill(image, (int)x - STAND_MARK, (int)y, (STAND_MARK * 2) + 1, 1, stand, PresenterPreview.OPAQUE);
         fill(image, (int)x, (int)y - STAND_MARK, 1, (STAND_MARK * 2) + 1, stand, PresenterPreview.OPAQUE);
      }

      return image;
   }

   private static void outline(PixelImage image, int x, int y, int size)
   {
      fill(image, x, y, size, 1, battler, PresenterPreview.OPAQUE);
      fill(image, x, y + size - 1, size, 1, battler, PresenterPreview.OPAQUE);
      fill(image, x, y, 1, size, battler, PresenterPreview.OPAQUE);
      fill(image, x + size - 1, y, 1, size, battler, PresenterPreview.OPAQUE);
   }

   /// <summary>Fills a rectangle.</summary>
   public static void fill(PixelImage image, int left, int top, int w, int h, (byte r, byte g, byte b) color,
                           int weight)
   {
      for (int y = Math.Max(0, top); y < Math.Min(image.h, top + h); y++)
      {
         for (int x = Math.Max(0, left); x < Math.Min(image.w, left + w); x++)
         {
            int at = (y * image.w) + x;
            image.set(at, (mixed(at, 0, color.r), mixed(at, PixelImage.GREEN, color.g),
                           mixed(at, PixelImage.BLUE, color.b)));
         }
      }

      byte mixed(int pixel, int channel, byte value)
      {
         int under = image.rgba[(pixel * PixelImage.RGBA_BYTES) + channel];
         return (byte)(((value * weight) + (under * (PresenterPreview.OPAQUE - weight))) / PresenterPreview.OPAQUE);
      }
   }
}
