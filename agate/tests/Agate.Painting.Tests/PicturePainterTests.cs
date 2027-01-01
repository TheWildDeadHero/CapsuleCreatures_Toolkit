using Jade.Core.Compilers;
using Xunit;

namespace Agate.Painting.Tests;

public sealed class PicturePainterTests
{
   private const uint RED = 0xFF0000;
   private const uint BLUE = 0x0000FF;

   /// <summary>Two pixels: a red one, and a clear one.</summary>
   private static PixelImage red_and_clear => new(2, 1, [255, 0, 0, 255, 0, 0, 0, 0]);

   [Fact]
   public void a_picture_is_enlarged_in_whole_squares()
   {
      PixelSurface surface = new(new PixelRect(0, 0, 8, 4));
      surface.fill(surface.part, new Rgba(0, 0, 255));
      PicturePainter.draw(surface, red_and_clear, 3, false);
      Assert.Equal(RED, surface[2, 2]);
      Assert.Equal(BLUE, surface[3, 0]);
      Assert.Equal(BLUE, surface[2, 3]);
   }

   [Fact]
   public void a_part_looks_like_the_same_part_of_the_whole()
   {
      PixelSurface whole = new(new PixelRect(0, 0, 40, 20));
      PixelSurface part = new(new PixelRect(13, 5, 9, 9));
      PicturePainter.draw(whole, red_and_clear, 20, true);
      PicturePainter.draw(part, red_and_clear, 20, true);

      for (int y = part.part.y; y < part.part.bottom; y++)
      {
         for (int x = part.part.x; x < part.part.right; x++)
         {
            Assert.Equal(whole[x, y], part[x, y]);
         }
      }
   }

   [Fact]
   public void clear_pixels_show_the_checkerboard()
   {
      PixelSurface surface = new(new PixelRect(0, 0, 64, 32));
      PicturePainter.draw(surface, red_and_clear, 32, true);
      Assert.Equal(RED, surface[0, 0]);
      Assert.NotEqual(surface[32, 0], surface[40, 0]);
      Assert.Equal(surface[32, 0], surface[40, 8]);
   }

   [Fact]
   public void the_background_at_the_edges_is_no_content()
   {
      const int WIDTH = 9;
      const int HEIGHT = 2;
      PixelImage image = new(WIDTH, HEIGHT);
      Assert.Equal(0, PicturePainter.content_across(image).width);

      // Something in the columns 3 and 5, in different rows.
      image.set(3, (255, 0, 0));
      image.set(WIDTH + 5, (255, 0, 0));
      Assert.Equal((3, 3), PicturePainter.content_across(image));

      // With a frame around it, all but the frame's own sides counts.
      image.set(0, (255, 0, 0));
      image.set(WIDTH - 1, (255, 0, 0));
      Assert.Equal((1, WIDTH - 2), PicturePainter.content_across(image));
   }
}
