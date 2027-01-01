using Agate.App.Native;
using Agate.Painting;
using Jade.Core.Compilers;

namespace Agate.App.Controls;

/// <summary>Small pictures of one size, as the system's lists show them. The first one is empty.</summary>
internal sealed class ImageStrip : IDisposable
{
   /// <summary>The color that stands for clear pixels.</summary>
   private static readonly Rgba clear = new(254, 1, 253);

   private readonly int w;
   private readonly int h;

   /// <summary>Creates the strip.</summary>
   public ImageStrip(int w, int h)
   {
      const int GROWTH = 16;
      (this.w, this.h) = (w, h);
      handle = Win32.ImageList_Create(w, h, SystemCode.IMAGES_COLOR_AND_MASK, 1, GROWTH);
      add(new PixelImage(w, h));
   }

   /// <summary>The system's handle.</summary>
   public nint handle { get; }

   /// <summary>Adds a picture, in the middle of its place.</summary>
   /// <returns>Its position.</returns>
   public int add(PixelImage picture)
   {
      PixelSurface surface = new(new PixelRect((picture.w - w) / 2, (picture.h - h) / 2, w, h));
      surface.fill(surface.part, clear);
      PicturePainter.draw(surface, picture, 1, false);
      return add(PaintedPart.make_bitmap(surface));
   }

   /// <summary>A strip with an empty and a ticked box, at positions 1 and 2.</summary>
   public static ImageStrip make_ticks()
   {
      const int SIZE = 16;
      const int BOX = 13;
      ImageStrip strip = new(SIZE, SIZE);

      foreach (uint state in new[] { SystemCode.DRAW_CHECK, SystemCode.DRAW_CHECK | SystemCode.DRAW_TICKED })
      {
         PixelSurface surface = new(new PixelRect(0, 0, SIZE, SIZE));
         surface.fill(surface.part, clear);
         nint bitmap = PaintedPart.make_bitmap(surface);
         nint context = Win32.CreateCompatibleDC(0);
         nint old_bitmap = Win32.SelectObject(context, bitmap);
         Rect box = new() { left = 1, top = 1, right = 1 + BOX, bottom = 1 + BOX };
         Win32.DrawFrameControl(context, box, SystemCode.DRAW_BUTTON, state);
         Win32.SelectObject(context, old_bitmap);
         Win32.DeleteDC(context);
         strip.add(bitmap);
      }

      return strip;
   }

   /// <inheritdoc/>
   public void Dispose() => Win32.ImageList_Destroy(handle);

   private int add(nint bitmap)
   {
      int position = Win32.ImageList_AddMasked(handle, bitmap, Dialogs.to_system(clear));
      Win32.DeleteObject(bitmap);
      return position;
   }
}
