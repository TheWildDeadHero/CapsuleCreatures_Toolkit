using Jade.Core.Compilers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;
using System.Runtime.InteropServices.WindowsRuntime;

namespace Jade.App.Panels;

/// <summary>Turns the core's pictures into ones the controls show.</summary>
internal static class Pictures
{
   /// <summary>A picture at the size of its pixels.</summary>
   public static Image image(PixelImage picture)
   {
      return new Image { Source = bitmap(picture), Width = picture.w, Height = picture.h };
   }

   private static WriteableBitmap bitmap(PixelImage picture)
   {
      WriteableBitmap made = new(picture.w, picture.h);
      byte[] pixels = new byte[picture.rgba.Length];

      // The bitmap wants blue first and the colors already weighted by the opacity.
      for (int i = 0; i < pixels.Length; i += PixelImage.RGBA_BYTES)
      {
         byte alpha = picture.rgba[i + PixelImage.ALPHA];
         byte weighted(int channel) => (byte)(picture.rgba[i + channel] * alpha / PixelImage.OPAQUE);
         pixels[i] = weighted(PixelImage.BLUE);
         pixels[i + PixelImage.GREEN] = weighted(PixelImage.GREEN);
         pixels[i + PixelImage.BLUE] = weighted(0);
         pixels[i + PixelImage.ALPHA] = alpha;
      }

      pixels.CopyTo(made.PixelBuffer);
      made.Invalidate();
      return made;
   }
}
