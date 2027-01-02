using Jade.Core.Editing;
using Jade.Core.Worlds;
using Microsoft.Graphics.Canvas;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.Foundation;

namespace Jade.App.Maps;

/// <summary>
/// The metatiles of the map's tilesets. A click picks one; a drag picks a rectangle inside one tileset to paint with.
/// </summary>
internal sealed partial class PaletteView : UserControl
{
   private const float FRAME_WIDTH = 2;

   private readonly CanvasVirtualControl canvas = new();
   private readonly ScrollViewer scroller;
   private readonly AtlasTexture texture = new();
   private MapSession? session;
   private PaletteLayout layout = new([], 0);
   private PalettePosition? anchor;

   /// <summary>Creates the view.</summary>
   public PaletteView()
   {
      scroller = new ScrollViewer { Content = canvas, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
      Content = scroller;
      canvas.HorizontalAlignment = HorizontalAlignment.Stretch;

      // At the top: in the middle it would move when the pane gets higher, and then stays empty.
      canvas.VerticalAlignment = VerticalAlignment.Top;
      canvas.ClearColor = ViewColors.BACKGROUND;
      canvas.RegionsInvalidated += draw_regions;
      canvas.PointerPressed += press;
      canvas.PointerMoved += move;
      canvas.PointerReleased += (_, e) => end_drag(e);
      canvas.PointerCaptureLost += (_, _) => anchor = null;
      SizeChanged += (_, e) =>
      {
         if (e.NewSize.Width != e.PreviousSize.Width)
         {
            arrange();
         }
      };
   }

   /// <summary>Raised with the metatile under the mouse, or null.</summary>
   public event Action<string?>? hovered;

   /// <summary>Shows a session's palette, or nothing.</summary>
   public void show(MapSession? shown)
   {
      session = shown;
      arrange();
   }

   /// <summary>Draws the picked metatiles' frames again.</summary>
   public void refresh_pick() => canvas.Invalidate();

   private void arrange()
   {
      Trial.log($"palette arrange {ActualWidth}x{ActualHeight} canvas {canvas.ActualWidth}x{canvas.ActualHeight}");
      layout = new PaletteLayout(session?.palette ?? [], ActualWidth);
      canvas.Height = layout.height;
      canvas.Invalidate();
   }

   private PalettePosition? position_at(PointerRoutedEventArgs e)
   {
      Point point = e.GetCurrentPoint(canvas).Position;
      return layout.position_at(point.X, point.Y);
   }

   private void press(object sender, PointerRoutedEventArgs e)
   {
      anchor = position_at(e);

      if (anchor is PalettePosition at)
      {
         session?.select_stamp(layout.stamp_between(at, at));
         canvas.CapturePointer(e.Pointer);
      }
   }

   private void move(object sender, PointerRoutedEventArgs e)
   {
      PalettePosition? position = position_at(e);
      hovered?.Invoke(position is PalettePosition under ? layout.name_at(under) : null);

      if (anchor is PalettePosition from && position is PalettePosition to &&
          layout.stamp_between(from, to) is Stamp stamp)
      {
         session?.select_stamp(stamp);
      }
   }

   private void end_drag(PointerRoutedEventArgs e)
   {
      anchor = null;
      canvas.ReleasePointerCapture(e.Pointer);
   }

   private void draw_regions(CanvasVirtualControl sender, CanvasRegionsInvalidatedEventArgs e)
   {
      Trial.log($"palette regions {string.Join(" ", e.InvalidatedRegions)} visible {e.VisibleRegion} canvas {sender.Size}");

      foreach (Rect region in e.InvalidatedRegions)
      {
         using CanvasDrawingSession drawing = sender.CreateDrawingSession(region);

         if (session is not null)
         {
            draw(drawing, session, region);
         }
      }
   }

   private void draw(CanvasDrawingSession drawing, MapSession shown, Rect region)
   {
      drawing.Antialiasing = CanvasAntialiasing.Aliased;
      CanvasBitmap sheet = texture.get(drawing, shown.atlas);
      HashSet<string> picked = shown.stamp?.names.ToHashSet() ?? [];

      foreach ((string name, int x, int y) in layout.pictures())
      {
         Rect target = new(x, y, PaletteLayout.PICTURE, PaletteLayout.PICTURE);

         if (target.Bottom < region.Top || target.Top > region.Bottom)
         {
            continue;
         }

         drawing.FillRectangle(target, Microsoft.UI.Colors.Black);
         drawing.DrawImage(sheet, target, AtlasTexture.source(shown.atlas, name), 1,
                           CanvasImageInterpolation.NearestNeighbor);

         if (picked.Contains(name))
         {
            drawing.FillRectangle(target, ViewColors.PICKED);
            Rect frame = new(target.X + 1, target.Y + 1, target.Width - FRAME_WIDTH, target.Height - FRAME_WIDTH);
            drawing.DrawRectangle(frame, ViewColors.HOVER, FRAME_WIDTH);
         }
      }
   }
}
