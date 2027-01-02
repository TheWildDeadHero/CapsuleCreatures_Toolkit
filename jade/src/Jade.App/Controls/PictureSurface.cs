using Jade.App.Maps;
using Microsoft.Graphics.Canvas;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Jade.App.Controls;

/// <summary>
/// A place to draw a picture on. Up to a size it is drawn whole. A larger one doesn't fit the graphics card, so only the
/// part in view is drawn; that kind of control is not used for all, because a small one stays empty after changes.
/// </summary>
internal sealed partial class PictureSurface : UserControl
{
   /// <summary>The longest side of a picture that is drawn whole.</summary>
   private const double LONGEST_WHOLE = 4096;

   private readonly Action<CanvasDrawingSession, Rect> draw;
   private CanvasControl? whole;
   private CanvasVirtualControl? partial;

   /// <summary>Creates it.</summary>
   /// <param name="draw">Draws the part of the picture inside a rectangle.</param>
   public PictureSurface(Action<CanvasDrawingSession, Rect> draw)
   {
      this.draw = draw;
      HorizontalAlignment = HorizontalAlignment.Left;
      VerticalAlignment = VerticalAlignment.Top;
   }

   /// <summary>Gives the picture a size and draws it again.</summary>
   public void resize(double width, double height)
   {
      Width = width;
      Height = height;

      if (Math.Max(width, height) <= LONGEST_WHOLE)
      {
         show_whole();
      }
      else
      {
         show_partial();
      }

      refresh();
   }

   /// <summary>Draws the picture again.</summary>
   public void refresh()
   {
      whole?.Invalidate();
      partial?.Invalidate();
   }

   private void show_whole()
   {
      if (whole is not null)
      {
         return;
      }

      partial = null;
      whole = new CanvasControl { ClearColor = ViewColors.BACKGROUND };
      whole.Draw += (sender, e) => draw(e.DrawingSession, new Rect(new Point(), sender.Size));
      Content = whole;
   }

   private void show_partial()
   {
      if (partial is not null)
      {
         return;
      }

      whole = null;
      partial = new CanvasVirtualControl { ClearColor = ViewColors.BACKGROUND };
      partial.RegionsInvalidated += (sender, e) =>
      {
         foreach (Rect region in e.InvalidatedRegions)
         {
            using CanvasDrawingSession drawing = sender.CreateDrawingSession(region);
            draw(drawing, region);
         }
      };
      Content = partial;
   }
}
