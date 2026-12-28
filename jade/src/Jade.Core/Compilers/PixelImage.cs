namespace Jade.Core.Compilers;

/// <summary>An image of 8-bit RGBA pixels.</summary>
/// <param name="w">Width, pixels.</param>
/// <param name="h">Height, pixels.</param>
/// <param name="rgba">Four bytes per pixel, rows first.</param>
public sealed record PixelImage(int w, int h, byte[] rgba)
{
   /// <summary>Bytes per pixel.</summary>
   public const int RGBA_BYTES = 4;

   /// <summary>Offset of green in a pixel.</summary>
   public const int GREEN = 1;

   /// <summary>Offset of blue in a pixel.</summary>
   public const int BLUE = 2;

   /// <summary>Offset of alpha in a pixel.</summary>
   public const int ALPHA = 3;

   /// <summary>Alpha of a pixel that hides what is behind it.</summary>
   public const byte OPAQUE = 255;

   /// <summary>Alpha from which a pixel counts as opaque.</summary>
   private const int OPAQUE_FROM = 128;

   /// <summary>A see-through image.</summary>
   public PixelImage(int w, int h) : this(w, h, new byte[w * h * RGBA_BYTES])
   {
   }

   /// <summary>Pixels.</summary>
   public int count => w * h;

   /// <summary>A pixel's 5-bit color, or null when it is transparent.</summary>
   public Color5? color_at(int pixel)
   {
      int at = pixel * RGBA_BYTES;
      return rgba[at + ALPHA] < OPAQUE_FROM ? null : Color5.from_rgb(rgba[at], rgba[at + GREEN], rgba[at + BLUE]);
   }

   /// <summary>Sets a pixel to an opaque color.</summary>
   public void set(int pixel, (byte r, byte g, byte b) color)
   {
      int at = pixel * RGBA_BYTES;
      (rgba[at], rgba[at + GREEN], rgba[at + BLUE], rgba[at + ALPHA]) = (color.r, color.g, color.b, OPAQUE);
   }

   /// <summary>A copy with every pixel of one color made transparent.</summary>
   public PixelImage keyed_out((byte r, byte g, byte b) key)
   {
      byte[] pixels = (byte[])rgba.Clone();

      for (int at = 0; at < pixels.Length; at += RGBA_BYTES)
      {
         if ((pixels[at], pixels[at + GREEN], pixels[at + BLUE]) == key)
         {
            pixels[at + ALPHA] = 0;
         }
      }

      return this with { rgba = pixels };
   }
}

/// <summary>An image of palette indices.</summary>
/// <param name="w">Width, pixels.</param>
/// <param name="h">Height, pixels.</param>
/// <param name="indices">One byte per pixel, rows first (0 is transparent).</param>
public sealed record IndexedImage(int w, int h, byte[] indices);
