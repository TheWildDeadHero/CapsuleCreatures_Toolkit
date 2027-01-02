using Jade.App.Maps;
using Jade.Core.Compilers;
using Jade.Core.Panels;
using Microsoft.Graphics.Canvas;
using Microsoft.Graphics.Canvas.UI.Xaml;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.ApplicationModel.DataTransfer;
using Windows.Foundation;
using Windows.Graphics.DirectX;
using Windows.System;
using Windows.UI;
using Windows.UI.Core;
using PictureNode = Jade.Core.Panels.Canvas;

namespace Jade.App.Panels;

/// <summary>A picture the panel draws.</summary>
internal sealed class ShownCanvas : Shown
{
   private const int CHECKER_SIZE = 8;
   private static readonly Color checker_light = Color.FromArgb(255, 90, 90, 90);
   private static readonly Color checker_dark = Color.FromArgb(255, 70, 70, 70);

   private readonly CanvasVirtualControl canvas = new();
   private readonly ContentControl place;
   private CanvasBitmap? bitmap;
   private CanvasDevice? device;

   /// <summary>Creates it.</summary>
   public ShownCanvas()
   {
      place = new ContentControl
      {
         Content = canvas, IsTabStop = true, HorizontalAlignment = HorizontalAlignment.Left,
         VerticalAlignment = VerticalAlignment.Top,
      };
      canvas.ClearColor = ViewColors.BACKGROUND;
      canvas.RegionsInvalidated += draw;
      canvas.PointerPressed += press;
      canvas.PointerMoved += move;
      canvas.DragOver += (_, e) => Drops.accept(e, picture.drop is not null);
      canvas.Drop += async (_, e) =>
      {
         Point at = e.GetPosition(canvas);

         if (await Drops.text_of(e) is string carried)
         {
            picture.drop?.Invoke(carried, pixel(at.X), pixel(at.Y));
         }
      };
      canvas.PointerReleased += release;
      canvas.PointerExited += (_, e) => tell(PointerPhase.Leave, e);
      canvas.DoubleTapped += (_, e) =>
      {
         Point at = e.GetPosition(canvas);
         picture.pointer?.Invoke(new PointerInput(PointerPhase.Press, pixel(at.X), pixel(at.Y), true, false,
                                                  is_held(VirtualKey.Shift), is_held(VirtualKey.Control), 2));
      };
      canvas.PointerWheelChanged += (_, e) =>
      {
         if (picture.wheel_zoom is not null && is_held(VirtualKey.Control))
         {
            picture.wheel_zoom(Math.Sign(e.GetCurrentPoint(canvas).Properties.MouseWheelDelta));
            e.Handled = true;
         }
      };
      place.KeyDown += (_, e) => e.Handled = picture.press_key?.Invoke(e.Key.ToString()) == true;
      canvas.Unloaded += (_, _) =>
      {
         bitmap?.Dispose();
         bitmap = null;
      };
   }

   /// <inheritdoc/>
   public override FrameworkElement element => place;

   private PictureNode picture => (PictureNode)node;

   /// <inheritdoc/>
   protected override void show(Node? before)
   {
      PictureNode? old = before as PictureNode;
      canvas.Width = picture.w * picture.zoom;
      Trial.log($"canvas show {picture.w}x{picture.h} zoom {picture.zoom} revision {picture.revision} loaded {canvas.IsLoaded}");
      canvas.Height = picture.h * picture.zoom;
      canvas.AllowDrop = picture.drop is not null;

      if (old is null || !Equals(old.revision, picture.revision) || (old.w, old.h) != (picture.w, picture.h))
      {
         bitmap?.Dispose();
         bitmap = null;
         canvas.Invalidate();
      }
      else if (old.zoom != picture.zoom)
      {
         canvas.Invalidate();
      }
   }

   private static bool is_held(VirtualKey key)
   {
      return InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(CoreVirtualKeyStates.Down);
   }

   private int pixel(double position) => (int)Math.Floor(position / picture.zoom);

   private void press(object sender, PointerRoutedEventArgs e)
   {
      place.Focus(FocusState.Pointer);
      canvas.CapturePointer(e.Pointer);
      tell(PointerPhase.Press, e);
   }

   private async void move(object sender, PointerRoutedEventArgs e)
   {
      tell(PointerPhase.Move, e);
      PointerPoint point = e.GetCurrentPoint(canvas);
      bool is_outside = point.Position.X < 0 || point.Position.Y < 0 || point.Position.X >= canvas.Width ||
                        point.Position.Y >= canvas.Height;

      if (is_outside && point.Properties.IsLeftButtonPressed && picture.drag?.Invoke() is string carried)
      {
         canvas.ReleasePointerCapture(e.Pointer);
         await Drops.carry(canvas, point, carried);
      }
   }

   private void release(object sender, PointerRoutedEventArgs e)
   {
      canvas.ReleasePointerCapture(e.Pointer);
      tell(PointerPhase.Release, e);
   }

   private void tell(PointerPhase phase, PointerRoutedEventArgs e)
   {
      PointerPoint point = e.GetCurrentPoint(canvas);
      bool is_right = point.Properties.IsRightButtonPressed ||
                      point.Properties.PointerUpdateKind == PointerUpdateKind.RightButtonReleased;
      picture.pointer?.Invoke(new PointerInput(
                                 phase, pixel(point.Position.X), pixel(point.Position.Y),
                                 point.Properties.IsLeftButtonPressed, is_right,
                                 e.KeyModifiers.HasFlag(VirtualKeyModifiers.Shift),
                                 e.KeyModifiers.HasFlag(VirtualKeyModifiers.Control)));
   }

   private void draw(CanvasVirtualControl sender, CanvasRegionsInvalidatedEventArgs e)
   {
      Trial.log($"canvas regions {string.Join(" ", e.InvalidatedRegions)} visible {e.VisibleRegion} canvas {sender.Size}");
      if (bitmap is null || device != sender.Device)
      {
         bitmap?.Dispose();
         PixelImage image = picture.paint();
         const float DPI = 96;
         bitmap = CanvasBitmap.CreateFromBytes(sender, image.rgba, image.w, image.h,
                                               DirectXPixelFormat.R8G8B8A8UIntNormalized, DPI,
                                               CanvasAlphaMode.Straight);
         device = sender.Device;
      }

      foreach (Rect region in e.InvalidatedRegions)
      {
         using CanvasDrawingSession drawing = sender.CreateDrawingSession(region);
         drawing.Antialiasing = CanvasAntialiasing.Aliased;

         if (picture.checkered)
         {
            draw_checkers(drawing, region);
         }

         drawing.DrawImage(bitmap, new Rect(0, 0, canvas.Width, canvas.Height), bitmap.Bounds, 1,
                           CanvasImageInterpolation.NearestNeighbor);
      }
   }

   private static void draw_checkers(CanvasDrawingSession drawing, Rect region)
   {
      drawing.FillRectangle(region, checker_dark);

      for (int y = (int)region.Top / CHECKER_SIZE; y * CHECKER_SIZE < region.Bottom; y++)
      {
         for (int x = (int)region.Left / CHECKER_SIZE; x * CHECKER_SIZE < region.Right; x++)
         {
            if ((x + y) % 2 == 0)
            {
               drawing.FillRectangle(x * CHECKER_SIZE, y * CHECKER_SIZE, CHECKER_SIZE, CHECKER_SIZE, checker_light);
            }
         }
      }
   }
}
