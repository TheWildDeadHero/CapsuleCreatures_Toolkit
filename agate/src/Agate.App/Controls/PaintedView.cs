using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>
/// A window that shows a drawing painted in memory, larger than itself where it scrolls. Only the part that needs it is
/// painted, and put on the screen at once, so nothing flickers.
/// </summary>
internal abstract unsafe class PaintedView : ScrollingWindow
{
   /// <summary>Creates the view.</summary>
   protected PaintedView(Element parent, uint style = 0) : base(parent, style)
   {
   }

   /// <summary>Paints a part of the drawing.</summary>
   /// <returns>Texts to write on it.</returns>
   protected abstract IReadOnlyList<PixelLabel> paint(PixelSurface surface);

   /// <summary>Handles the mouse. The place is in the drawing's pixels.</summary>
   protected virtual void on_press(int x, int y, bool is_right)
   {
   }

   /// <summary>Handles a move of the mouse.</summary>
   protected virtual void on_move(int x, int y)
   {
   }

   /// <summary>Handles the end of a drag.</summary>
   protected virtual void on_release()
   {
   }

   /// <summary>Handles the mouse going away: from the view, or, during a drag, to another window.</summary>
   protected virtual void on_leave()
   {
   }

   /// <summary>Handles the drag being taken away by the system.</summary>
   protected virtual void on_drag_lost()
   {
   }

   /// <summary>Handles the wheel with Ctrl held.</summary>
   protected virtual void on_zoom(int direction)
   {
   }

   /// <summary>Has a part of the drawing painted again.</summary>
   protected void invalidate_drawing(PixelRect part)
   {
      invalidate(part with { x = part.x - offset.x, y = part.y - offset.y });
   }

   /// <summary>Starts a drag: the view gets the mouse until the button goes up.</summary>
   protected void hold_mouse() => Win32.SetCapture(handle);

   /// <inheritdoc/>
   protected override nint? on_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.ERASE_BACKGROUND:
            return 1;

         case WindowMessage.PAINT:
            PaintedPart.show(handle, offset, paint);
            return 0;

         case WindowMessage.LEFT_DOWN or WindowMessage.RIGHT_DOWN:
            take_focus();
            on_press(low(l) + offset.x, high(l) + offset.y, message == WindowMessage.RIGHT_DOWN);
            return 0;

         case WindowMessage.MOUSE_MOVE:
            watch_leaving();
            on_move(low(l) + offset.x, high(l) + offset.y);
            return 0;

         case WindowMessage.LEFT_UP or WindowMessage.RIGHT_UP:
            // The drag ends first, so giving the mouse back does not count as losing it.
            on_release();
            Win32.ReleaseCapture();
            return 0;

         case WindowMessage.CAPTURE_CHANGED:
            on_drag_lost();
            return 0;

         case WindowMessage.MOUSE_LEAVE:
            on_leave();
            return 0;

         case WindowMessage.MOUSE_WHEEL when (w & InputCode.WITH_CONTROL) != 0:
            on_zoom(Math.Sign(high(w)));
            return 0;

         default:
            return base.on_message(message, w, l);
      }
   }
}
