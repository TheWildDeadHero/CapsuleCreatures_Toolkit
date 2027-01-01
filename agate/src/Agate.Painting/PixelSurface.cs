using Jade.Core.Compilers;
using Jade.Core.Drawing;

namespace Agate.Painting;

/// <summary>A color with opacity.</summary>
/// <param name="r">Red, 0-255.</param>
/// <param name="g">Green, 0-255.</param>
/// <param name="b">Blue, 0-255.</param>
/// <param name="a">Opacity, 0-255.</param>
public readonly record struct Rgba(byte r, byte g, byte b, byte a = byte.MaxValue);

/// <summary>A rectangle of pixels.</summary>
/// <param name="x">Left column.</param>
/// <param name="y">Top row.</param>
/// <param name="w">Columns.</param>
/// <param name="h">Rows.</param>
public readonly record struct PixelRect(int x, int y, int w, int h)
{
   /// <summary>The first column right of it.</summary>
   public int right => x + w;

   /// <summary>The first row below it.</summary>
   public int bottom => y + h;

   /// <summary>Whether it holds no pixel.</summary>
   public bool is_empty => w <= 0 || h <= 0;

   /// <summary>The pixels both rectangles hold.</summary>
   public PixelRect cut_to(PixelRect other)
   {
      int left = Math.Max(x, other.x);
      int top = Math.Max(y, other.y);
      return new PixelRect(left, top, Math.Max(0, Math.Min(right, other.right) - left),
                           Math.Max(0, Math.Min(bottom, other.bottom) - top));
   }

   /// <summary>The rectangle, larger on every side.</summary>
   public PixelRect grown(int by) => new(x - by, y - by, w + by + by, h + by + by);
}

/// <summary>
/// A picture painted in memory, for windows without a graphics card's help. It covers a part of a larger drawing:
/// everything is given in the drawing's pixels, and what lies outside the part is left out.
/// </summary>
public sealed class PixelSurface
{
   private const int RED_SHIFT = 16;
   private const int GREEN_SHIFT = 8;
   private const uint CHANNEL = byte.MaxValue;

   /// <summary>Length of a dash of a dashed frame, and of the gap after it.</summary>
   private const int DASH = 4;

   /// <summary>Creates a black surface.</summary>
   /// <param name="part">The pixels of the drawing it covers.</param>
   public PixelSurface(PixelRect part)
   {
      this.part = part;
      pixels = new uint[Math.Max(0, part.w) * Math.Max(0, part.h)];
   }

   /// <summary>The pixels of the drawing it covers.</summary>
   public PixelRect part { get; }

   /// <summary>The pixels as 0x00RRGGBB, rows first from the top: what Windows calls a 32-bit bitmap.</summary>
   public uint[] pixels { get; }

   /// <summary>The number of an opaque color.</summary>
   public static uint pack(Rgba color) => (uint)(color.r << RED_SHIFT | color.g << GREEN_SHIFT | color.b);

   /// <summary>A pixel, in the drawing's coordinates.</summary>
   public uint this[int x, int y] => pixels[offset_of(x, y)];

   /// <summary>A stretch of a row's pixels, in the drawing's coordinates. It must lie inside the part.</summary>
   public Span<uint> row(int x, int y, int w) => pixels.AsSpan(offset_of(x, y), w);

   /// <summary>A pixel with a color over it.</summary>
   public static uint blend(uint below, Rgba above)
   {
      return above.a switch
      {
         byte.MaxValue => pack(above),
         0 => below,
         _ => blend(below, pack(above), above.a),
      };
   }

   /// <summary>Fills a rectangle, over what is there when the color is see-through.</summary>
   public void fill(PixelRect rect, Rgba color)
   {
      PixelRect covered = rect.cut_to(part);
      uint packed = pack(color);

      if (covered.is_empty)
      {
         return;
      }

      for (int y = covered.y; y < covered.bottom; y++)
      {
         Span<uint> row = pixels.AsSpan(offset_of(covered.x, y), covered.w);

         if (color.a == byte.MaxValue)
         {
            row.Fill(packed);
            continue;
         }

         foreach (ref uint pixel in row)
         {
            pixel = blend(pixel, packed, color.a);
         }
      }
   }

   /// <summary>Draws a rectangle's outline, inside it.</summary>
   /// <param name="rect">The rectangle.</param>
   /// <param name="color">The line's color.</param>
   /// <param name="width">The line's width.</param>
   /// <param name="is_dashed">Whether the line has gaps.</param>
   public void frame(PixelRect rect, Rgba color, int width = 1, bool is_dashed = false)
   {
      int length = is_dashed ? DASH : Math.Max(rect.w, rect.h);
      int step = is_dashed ? DASH + DASH : Math.Max(1, length);

      for (int x = rect.x; x < rect.right; x += step)
      {
         int run = Math.Min(length, rect.right - x);
         fill(new PixelRect(x, rect.y, run, width), color);
         fill(new PixelRect(x, rect.bottom - width, run, width), color);
      }

      // The corners belong to the lines above.
      for (int y = rect.y + width; y < rect.bottom - width; y += step)
      {
         int run = Math.Min(length, rect.bottom - width - y);
         fill(new PixelRect(rect.x, y, width, run), color);
         fill(new PixelRect(rect.right - width, y, width, run), color);
      }
   }

   /// <summary>Draws a metatile's picture enlarged or reduced to a square, without smoothing.</summary>
   /// <param name="atlas">The pictures.</param>
   /// <param name="name">The metatile.</param>
   /// <param name="target">Where it goes.</param>
   /// <param name="opacity">0-255.</param>
   public void draw_metatile(MetatileAtlas atlas, string? name, PixelRect target, byte opacity = byte.MaxValue)
   {
      PixelRect covered = target.cut_to(part);
      (int left, int top) = atlas.corner_of(name);
      byte[] source = atlas.image.rgba;

      for (int y = covered.y; y < covered.bottom; y++)
      {
         int source_y = top + (y - target.y) * MetatileAtlas.METATILE / target.h;
         Span<uint> row = pixels.AsSpan(offset_of(covered.x, y), covered.w);

         for (int i = 0; i < row.Length; i++)
         {
            int source_x = left + (covered.x + i - target.x) * MetatileAtlas.METATILE / target.w;
            int at = (source_y * atlas.image.w + source_x) * PixelImage.RGBA_BYTES;

            // The sheet's pixels are either fully there or not at all.
            if (source[at + PixelImage.ALPHA] != 0)
            {
               uint color = pack(new Rgba(source[at], source[at + PixelImage.GREEN],
                                          source[at + PixelImage.BLUE]));
               row[i] = opacity == byte.MaxValue ? color : blend(row[i], color, opacity);
            }
         }
      }
   }

   private int offset_of(int x, int y) => (y - part.y) * part.w + x - part.x;

   private static uint blend(uint below, uint above, byte opacity)
   {
      uint mix(int shift)
      {
         uint under = (below >> shift) & CHANNEL;
         uint over = (above >> shift) & CHANNEL;
         return (over * opacity + under * (CHANNEL - opacity)) / CHANNEL << shift;
      }

      return mix(RED_SHIFT) | mix(GREEN_SHIFT) | mix(0);
   }
}
