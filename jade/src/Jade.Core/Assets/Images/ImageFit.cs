using Jade.Core.Compilers;
using Jade.Core.Documents;

namespace Jade.Core.Assets.Images;

/// <summary>How an image of another size is brought to the wanted one.</summary>
public enum FitMode
{
   /// <summary>Placed in the middle, cropped or padded with transparent pixels.</summary>
   Center,

   /// <summary>Scaled to fit by picking pixels.</summary>
   Nearest,

   /// <summary>Scaled to fit by averaging pixels.</summary>
   Smooth,
}

/// <summary>Which pixels of an imported image are transparent.</summary>
public enum TransparencyMode
{
   /// <summary>Those its alpha says.</summary>
   Alpha,

   /// <summary>Those with the top-left pixel's color too.</summary>
   Corner,

   /// <summary>Those with a chosen color too.</summary>
   Color,
}

/// <summary>Brings imported images to the size of a sprite. All math is in whole numbers.</summary>
public static class ImageFit
{
   private const int HALF = 2;

   /// <summary>The image mirrored left to right.</summary>
   public static PixelImage mirror(PixelImage image) => flip(image, true, false);

   /// <summary>The image mirrored left to right, top to bottom, or both.</summary>
   public static PixelImage flip(PixelImage image, bool horizontal, bool vertical)
   {
      PixelImage flipped = new(image.w, image.h);

      for (int y = 0; y < image.h; y++)
      {
         for (int x = 0; x < image.w; x++)
         {
            copy_pixel(image, horizontal ? image.w - 1 - x : x, vertical ? image.h - 1 - y : y, flipped, x, y);
         }
      }

      return flipped;
   }

   /// <summary>The image in the middle of a canvas; what does not fit is cut off.</summary>
   public static PixelImage center(PixelImage image, int w, int h)
   {
      PixelImage canvas = new(w, h);
      int left = (w - image.w) >> 1;
      int top = (h - image.h) >> 1;

      for (int y = Math.Max(0, top); y < Math.Min(h, top + image.h); y++)
      {
         for (int x = Math.Max(0, left); x < Math.Min(w, left + image.w); x++)
         {
            copy_pixel(image, x - left, y - top, canvas, x, y);
         }
      }

      return canvas;
   }

   /// <summary>Scales by picking the pixel at each place.</summary>
   public static PixelImage scale_nearest(PixelImage image, int w, int h)
   {
      PixelImage scaled = new(w, h);

      for (int y = 0; y < h; y++)
      {
         for (int x = 0; x < w; x++)
         {
            copy_pixel(image, x * image.w / w, y * image.h / h, scaled, x, y);
         }
      }

      return scaled;
   }

   /// <summary>Scales down by averaging, colors weighted by alpha; an enlargement picks pixels.</summary>
   public static PixelImage scale_smooth(PixelImage image, int w, int h)
   {
      if (w >= image.w && h >= image.h)
      {
         return scale_nearest(image, w, h);
      }

      PixelImage scaled = new(w, h);

      for (int y = 0; y < h; y++)
      {
         (int top, int bottom) = covered(y, image.h, h);

         for (int x = 0; x < w; x++)
         {
            (int left, int right) = covered(x, image.w, w);
            average(image, left, top, right, bottom, scaled.rgba.AsSpan((y * w + x) * PixelImage.RGBA_BYTES));
         }
      }

      return scaled;
   }

   /// <summary>Brings an image to a size.</summary>
   public static PixelImage fit(PixelImage image, int w, int h, FitMode mode = FitMode.Center)
   {
      if ((image.w, image.h) == (w, h) || image.count == 0)
      {
         return image.count == 0 ? new PixelImage(w, h) : image;
      }

      if (mode == FitMode.Center)
      {
         return center(image, w, h);
      }

      // The aspect ratios compared without division; the side that does not fill the canvas is rounded.
      (int scaled_w, int scaled_h) = image.w * h > image.h * w
         ? (w, Math.Max(1, (image.h * w + image.w / HALF) / image.w))
         : (Math.Max(1, (image.w * h + image.h / HALF) / image.h), h);
      PixelImage scaled = mode == FitMode.Nearest ? scale_nearest(image, scaled_w, scaled_h)
                                                  : scale_smooth(image, scaled_w, scaled_h);
      return center(scaled, w, h);
   }

   /// <summary>The top-left pixel's color, or null for an empty image.</summary>
   public static (byte r, byte g, byte b)? corner_color(PixelImage image)
   {
      return image.count == 0 ? null : (image.rgba[0], image.rgba[PixelImage.GREEN], image.rgba[PixelImage.BLUE]);
   }

   /// <summary>Makes an imported image ready: transparency first, then the size.</summary>
   /// <param name="image">The image.</param>
   /// <param name="w">Wanted width.</param>
   /// <param name="h">Wanted height.</param>
   /// <param name="mode">How it is fitted.</param>
   /// <param name="transparency">Which pixels are transparent.</param>
   /// <param name="color">The color for <see cref="TransparencyMode.Color"/>.</param>
   public static PixelImage prepare(PixelImage image, int w, int h, FitMode mode = FitMode.Center,
                                    TransparencyMode transparency = TransparencyMode.Alpha,
                                    (byte r, byte g, byte b)? color = null)
   {
      if (transparency == TransparencyMode.Color && color is null)
      {
         throw new DocumentError("transparency 'color' needs a color");
      }

      (byte, byte, byte)? key = transparency switch
      {
         TransparencyMode.Corner => corner_color(image),
         TransparencyMode.Color => color,
         _ => null,
      };
      return fit(key is (byte, byte, byte) cleared ? image.keyed_out(cleared) : image, w, h, mode);
   }

   private static void copy_pixel(PixelImage from, int from_x, int from_y, PixelImage to, int x, int y)
   {
      from.rgba.AsSpan((from_y * from.w + from_x) * PixelImage.RGBA_BYTES, PixelImage.RGBA_BYTES)
          .CopyTo(to.rgba.AsSpan((y * to.w + x) * PixelImage.RGBA_BYTES));
   }

   /// <summary>The source pixels under one scaled pixel, at least one.</summary>
   private static (int first, int end) covered(int place, int source, int scaled)
   {
      int first = place * source / scaled;
      return (first, Math.Max(first + 1, (place + 1) * source / scaled));
   }

   private static void average(PixelImage image, int left, int top, int right, int bottom, Span<byte> pixel)
   {
      long red = 0, green = 0, blue = 0, alpha = 0;

      for (int y = top; y < bottom; y++)
      {
         for (int x = left; x < right; x++)
         {
            ReadOnlySpan<byte> source = image.rgba.AsSpan((y * image.w + x) * PixelImage.RGBA_BYTES);
            int weight = source[PixelImage.ALPHA];
            red += source[0] * weight;
            green += source[PixelImage.GREEN] * weight;
            blue += source[PixelImage.BLUE] * weight;
            alpha += weight;
         }
      }

      if (alpha == 0)
      {
         return;
      }

      long count = (right - left) * (bottom - top);
      pixel[0] = (byte)((red + alpha / HALF) / alpha);
      pixel[PixelImage.GREEN] = (byte)((green + alpha / HALF) / alpha);
      pixel[PixelImage.BLUE] = (byte)((blue + alpha / HALF) / alpha);
      pixel[PixelImage.ALPHA] = (byte)((alpha + count / HALF) / count);
   }
}
