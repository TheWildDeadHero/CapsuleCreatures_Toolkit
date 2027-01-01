using Jade.Core.Assets.Texts;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Assets;
using Jade.Core.Drawing;
using Jade.Core.Json;

namespace Jade.Core.Assets.Boxes;

/// <summary>Draws a text box on the screen as the engine does.</summary>
public static class BoxPicture
{
   private const int ARROW_GAP = 2;
   private const int PIXEL_BITS = 4;
   private const int PIXEL_MASK = 15;

   /// <summary>The cells of a style's frame, each with its part.</summary>
   public static List<(int x, int y, int part)> frame_cells(JsonObject style)
   {
      (int left, int top) = (BoxStyle.window(style, "x"), BoxStyle.window(style, "y"));
      (int right, int bottom) = (left + BoxStyle.window(style, "width"), top + BoxStyle.window(style, "height"));
      (int x0, int y0) = (left - BoxStyle.frame(style, "pad_left") - 1, top - BoxStyle.frame(style, "pad_top") - 1);
      (int x1, int y1) = (right + BoxStyle.frame(style, "pad_right"), bottom + BoxStyle.frame(style, "pad_bottom"));
      List<(int, int, int)> cells = [];

      for (int y = Math.Max(0, y0); y <= y1; y++)
      {
         for (int x = Math.Max(0, x0); x <= x1; x++)
         {
            if (x < left || x >= right || y < top || y >= bottom)
            {
               cells.Add((x, y, part_of(y, y0, y1) * BoxLimits.FRAME_COLUMNS + part_of(x, x0, x1)));
            }
         }
      }

      return cells;
   }

   /// <summary>The pixels of the nine parts of a frame, a tile each.</summary>
   public static byte[][] frame_parts(JsonObject style, string folder)
   {
      const int TILE = BoxLimits.TILE;

      if (picture_of(style, folder) is IndexedImage image)
      {
         return Enumerable.Range(0, BoxLimits.FRAME_PARTS).Select(part => Enumerable.Range(0, TILE * TILE).Select(
            i => image.indices[(part / BoxLimits.FRAME_COLUMNS * TILE + i / TILE) * image.w +
                               part % BoxLimits.FRAME_COLUMNS * TILE + i % TILE]).ToArray()).ToArray();
      }

      (int outer, int inner) = BoxStyle.frame_entries(style);
      int fill = BoxStyle.window(style, "background");
      return Enumerable.Range(0, BoxLimits.FRAME_PARTS).Select(part => Enumerable.Range(0, TILE * TILE).Select(i =>
      {
         int depth = Math.Min(from_edge(i % TILE, part % BoxLimits.FRAME_COLUMNS),
                              from_edge(i / TILE, part / BoxLimits.FRAME_COLUMNS));
         return (byte)(depth == 0 ? outer : depth == 1 ? inner : fill);
      }).ToArray()).ToArray();
   }

   /// <summary>The screen with a style's frame and window.</summary>
   /// <param name="style">The style.</param>
   /// <param name="folder">The manifest's folder.</param>
   /// <param name="w">Pixels across what the window shows.</param>
   /// <param name="h">Pixels down it.</param>
   /// <param name="pixels">What it shows, or null for nothing.</param>
   public static PixelImage draw(JsonObject style, string folder, int w = 0, int h = 0, byte[]? pixels = null)
   {
      const int TILE = BoxLimits.TILE;
      TextPens pens = BoxStyle.pens(style);
      PixelImage image = new(BoxLimits.SCREEN_COLUMNS * TILE, BoxLimits.SCREEN_ROWS * TILE);
      image.fill(0, 0, image.w, image.h, rgb(pens, 0));

      if (style.get(BoxSettings.FRAME) is not null)
      {
         draw_frame(image, style, folder);
      }

      (int left, int top) = (BoxStyle.window(style, "x") * TILE, BoxStyle.window(style, "y") * TILE);
      (int across, int down) = (BoxStyle.window(style, "width") * TILE, BoxStyle.window(style, "height") * TILE);
      image.fill(left, top, across, down, rgb(pens, pens.background));

      for (int i = 0; i < pixels?.Length; i++)
      {
         if (i % w < across && i / w < Math.Min(h, down))
         {
            put(image, left + i % w, top + i / w, rgb(pens, pixels[i]));
         }
      }

      return image;
   }

   /// <summary>The steps of a style's arrow picture side by side, or null.</summary>
   public static PixelImage? arrow_strip(JsonObject style, string folder)
   {
      if (BoxStyle.compiled_arrow(style, folder) is not CompiledArrow arrow)
      {
         return null;
      }

      const int WIDTH = TextBoxCompiler.ARROW_WIDTH;
      TextPens pens = BoxStyle.pens(style);
      PixelImage image = new(arrow.steps.Count * (WIDTH + ARROW_GAP) - ARROW_GAP, arrow.height);
      image.fill(0, 0, image.w, image.h, rgb(pens, 0));

      for (int i = 0; i < arrow.steps.Count; i++)
      {
         int left = i * (WIDTH + ARROW_GAP);
         image.fill(left, 0, WIDTH, arrow.height, rgb(pens, pens.background));

         for (int y = 0; y < arrow.height && arrow.steps[i] + y < arrow.rows.Count; y++)
         {
            for (int x = 0; x < WIDTH; x++)
            {
               int entry = (int)(arrow.rows[arrow.steps[i] + y] >> (x * PIXEL_BITS) & PIXEL_MASK);

               if (entry != 0)
               {
                  put(image, left + x, y, rgb(pens, entry));
               }
            }
         }
      }

      return image;
   }

   /// <summary>A palette entry's color.</summary>
   internal static (byte, byte, byte) rgb(TextPens pens, int entry)
   {
      Rgb color = pens.color(entry);
      return (color.r, color.g, color.b);
   }

   /// <summary>Sets a pixel when it is inside.</summary>
   internal static void put(PixelImage image, int x, int y, (byte, byte, byte) color)
   {
      if (x >= 0 && x < image.w && y >= 0 && y < image.h)
      {
         image.set(y * image.w + x, color);
      }
   }

   private static void draw_frame(PixelImage image, JsonObject style, string folder)
   {
      const int TILE = BoxLimits.TILE;
      TextPens pens = BoxStyle.frame_pens(style);
      byte[][] parts = frame_parts(style, folder);

      foreach ((int x, int y, int part) in frame_cells(style))
      {
         for (int i = 0; i < parts[part].Length; i++)
         {
            // Entry 0 is clear.
            if (parts[part][i] != 0)
            {
               put(image, x * TILE + i % TILE, y * TILE + i / TILE, rgb(pens, parts[part][i]));
            }
         }
      }
   }

   private static int part_of(int at, int first, int last)
   {
      return at == first ? 0 : at == last ? BoxLimits.FRAME_COLUMNS - 1 : 1;
   }

   private static int from_edge(int at, int part)
   {
      return part == 0 ? at : part == BoxLimits.FRAME_COLUMNS - 1 ? BoxLimits.TILE - 1 - at : BoxLimits.TILE;
   }

   private static IndexedImage? picture_of(JsonObject style, string folder)
   {
      string? file = BoxStyle.frame_image(style) ?? BoxStyle.preview_image(style);

      if (file is null)
      {
         return null;
      }

      try
      {
         return PngFile.read_indices(Path.Combine(folder, file)) is
                { w: TextBoxCompiler.FRAME_PIXELS, h: TextBoxCompiler.FRAME_PIXELS } image ? image : null;
      }
      catch (Exception e) when (e is ManifestError or IOException or UnauthorizedAccessException)
      {
         return null;
      }
   }
}
