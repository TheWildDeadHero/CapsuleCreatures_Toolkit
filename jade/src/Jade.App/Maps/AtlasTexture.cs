using Jade.Core.Compilers;
using Jade.Core.Drawing;
using Microsoft.Graphics.Canvas;
using Windows.Foundation;
using Windows.Graphics.DirectX;

namespace Jade.App.Maps;

/// <summary>The metatile pictures on the graphics card, uploaded again when they or the card change.</summary>
internal sealed partial class AtlasTexture : IDisposable
{
   private MetatileAtlas? uploaded;
   private CanvasDevice? device;
   private CanvasBitmap? bitmap;

   /// <summary>The sheet of an atlas for a canvas.</summary>
   public CanvasBitmap get(ICanvasResourceCreator canvas, MetatileAtlas atlas)
   {
      if (bitmap is null || uploaded != atlas || device != canvas.Device)
      {
         bitmap?.Dispose();
         PixelImage image = atlas.image;

         // One pixel per unit (96 dpi), so a metatile's corner is its position on the sheet.
         const float DPI = 96;
         bitmap = CanvasBitmap.CreateFromBytes(canvas, image.rgba, image.w, image.h,
                                               DirectXPixelFormat.R8G8B8A8UIntNormalized, DPI);
         (uploaded, device) = (atlas, canvas.Device);
      }

      return bitmap;
   }

   /// <summary>Where a metatile is on the sheet.</summary>
   public static Rect source(MetatileAtlas atlas, string? name)
   {
      (int x, int y) = atlas.corner_of(name);
      return new Rect(x, y, MetatileAtlas.METATILE, MetatileAtlas.METATILE);
   }

   /// <inheritdoc/>
   public void Dispose() => bitmap?.Dispose();
}
