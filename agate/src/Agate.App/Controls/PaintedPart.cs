using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>Puts pictures painted in memory on the screen, or into the system's own pictures.</summary>
internal static unsafe class PaintedPart
{
   private const int BITS_PER_PIXEL = 32;

   /// <summary>Makes one of the system's bitmaps out of a picture. The caller deletes it.</summary>
   public static nint make_bitmap(PixelSurface surface)
   {
      nint screen = Win32.GetDC(0);
      nint memory = Win32.CreateCompatibleDC(screen);
      nint bitmap = Win32.CreateCompatibleBitmap(screen, surface.part.w, surface.part.h);
      nint old_bitmap = Win32.SelectObject(memory, bitmap);
      put(memory, surface);
      Win32.SelectObject(memory, old_bitmap);
      Win32.DeleteDC(memory);
      Win32.ReleaseDC(0, screen);
      return bitmap;
   }

   /// <summary>Paints what a window has to paint again.</summary>
   /// <param name="window">The window.</param>
   /// <param name="offset">The drawing's pixel at the window's left and top edge.</param>
   /// <param name="paint">Paints a part of the drawing and returns the texts to write on it.</param>
   public static void show(nint window, (int x, int y) offset, Func<PixelSurface, IReadOnlyList<PixelLabel>> paint)
   {
      nint screen = Win32.BeginPaint(window, out PaintInfo request);
      PixelRect part = new(request.rect.left, request.rect.top, request.rect.right - request.rect.left,
                           request.rect.bottom - request.rect.top);

      if (!part.is_empty)
      {
         PixelSurface surface = new(part with { x = part.x + offset.x, y = part.y + offset.y });
         IReadOnlyList<PixelLabel> labels = paint(surface);
         copy(screen, part, surface, labels);
      }

      Win32.EndPaint(window, request);
   }

   /// <summary>Puts a painted part on the screen, by way of a bitmap the texts are written on.</summary>
   private static void copy(nint screen, PixelRect part, PixelSurface surface, IReadOnlyList<PixelLabel> labels)
   {
      nint memory = Win32.CreateCompatibleDC(screen);
      nint bitmap = Win32.CreateCompatibleBitmap(screen, part.w, part.h);
      nint old_bitmap = Win32.SelectObject(memory, bitmap);
      put(memory, surface);

      if (labels.Count > 0)
      {
         write(memory, surface.part, labels);
      }

      Win32.BitBlt(screen, part.x, part.y, part.w, part.h, memory, 0, 0, SystemCode.COPY);
      Win32.SelectObject(memory, old_bitmap);
      Win32.DeleteObject(bitmap);
      Win32.DeleteDC(memory);
   }

   private static void write(nint context, PixelRect part, IReadOnlyList<PixelLabel> labels)
   {
      const uint WHITE = 0xFFFFFF;
      const uint BLACK = 0;
      nint old_font = Win32.SelectObject(context, Fonts.get(FontKind.Plain));
      Win32.SetBkMode(context, SystemCode.TRANSPARENT);

      // Every shadow first: changing the color for each text would take longer.
      foreach ((uint color, int shift) in new[] { (BLACK, 1), (WHITE, 0) })
      {
         Win32.SetTextColor(context, color);

         foreach (PixelLabel label in labels)
         {
            Win32.TextOutW(context, label.x - part.x + shift, label.y - part.y + shift, label.text, label.text.Length);
         }
      }

      Win32.SelectObject(context, old_font);
   }

   private static void put(nint context, PixelSurface surface)
   {
      (int w, int h) = (surface.part.w, surface.part.h);
      BitmapHeader header = new()
      {
         size = sizeof(BitmapHeader), w = w, h = -h, planes = 1, bits_per_pixel = BITS_PER_PIXEL,
      };

      fixed (uint* pixels = surface.pixels)
      {
         Win32.SetDIBitsToDevice(context, 0, 0, (uint)w, (uint)h, 0, 0, 0, (uint)h, pixels, header, 0);
      }
   }
}
