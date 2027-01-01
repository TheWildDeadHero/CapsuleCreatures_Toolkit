using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;

namespace Jade.Core.Drawing;

/// <summary>Simple shapes and letters for the editor's own pictures, such as timelines.</summary>
internal static class PixelDrawing
{
   /// <summary>Fills a rectangle; what is outside the picture is left out.</summary>
   public static void fill(this PixelImage image, int left, int top, int w, int h, (byte, byte, byte) color)
   {
      for (int y = Math.Max(0, top); y < Math.Min(image.h, top + h); y++)
      {
         for (int x = Math.Max(0, left); x < Math.Min(image.w, left + w); x++)
         {
            image.set(y * image.w + x, color);
         }
      }
   }

   /// <summary>Draws the edge of a rectangle.</summary>
   public static void frame(this PixelImage image, int left, int top, int w, int h, (byte, byte, byte) color)
   {
      image.fill(left, top, w, 1, color);
      image.fill(left, top + h - 1, w, 1, color);
      image.fill(left, top, 1, h, color);
      image.fill(left + w - 1, top, 1, h, color);
   }

   /// <summary>Draws a line.</summary>
   public static void line(this PixelImage image, int x0, int y0, int x1, int y1, (byte, byte, byte) color)
   {
      int steps = Math.Max(1, Math.Max(Math.Abs(x1 - x0), Math.Abs(y1 - y0)));

      for (int i = 0; i <= steps; i++)
      {
         image.fill(x0 + (int)Math.Round((double)(x1 - x0) * i / steps), y0 +
                    (int)Math.Round((double)(y1 - y0) * i / steps),
                    1, 1, color);
      }
   }

   /// <summary>Writes a text with the engine's 8 x 8 font (nothing when there is no engine).</summary>
   /// <param name="image">The picture.</param>
   /// <param name="left">Where the text starts.</param>
   /// <param name="top">The top of its line.</param>
   /// <param name="text">The text.</param>
   /// <param name="color">The letters' color.</param>
   /// <param name="end">Where it is cut off, or null for the picture's edge.</param>
   public static void write(this PixelImage image, int left, int top, string text, (byte, byte, byte) color,
                            int? end = null)
   {
      PageFont font = PageFont.ENGINE;

      foreach (char letter in text)
      {
         if (font.page.table.TryGetValue($"{letter}", out int[]? codes) &&
             font.glyphs.TryGetValue(codes[0], out byte[]? cell))
         {
            for (int i = 0; i < cell.Length; i++)
            {
               int x = left + i % CellFont.CELL;

               if (cell[i] == CellFont.INK && x < (end ?? image.w))
               {
                  image.fill(x, top + i / CellFont.CELL, 1, 1, color);
               }
            }
         }

         left += CellFont.CELL;
      }
   }
}
