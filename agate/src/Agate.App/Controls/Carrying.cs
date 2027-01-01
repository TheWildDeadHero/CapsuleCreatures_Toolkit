using Agate.App.Native;

namespace Agate.App.Controls;

/// <summary>A control that takes texts carried from another one.</summary>
internal interface ICarryTarget
{
   /// <summary>Whether it takes one now.</summary>
   bool takes_carried { get; }

   /// <summary>Takes a text.</summary>
   /// <param name="carried">The text.</param>
   /// <param name="place">Where it was dropped, on the screen.</param>
   void take_carried(string carried, Point place);
}

/// <summary>Carries a text with the mouse from one control to another one of the program.</summary>
internal static class Carrying
{
   /// <summary>Follows the mouse until the button comes up, and gives the text to the control there.</summary>
   /// <param name="from">The control it comes from, which gets the mouse meanwhile.</param>
   /// <param name="carried">The text.</param>
   public static void run(Element from, string carried)
   {
      ICarryTarget? target = null;
      Point place = default;
      bool is_over = false;
      Win32.SetCapture(from.handle);

      while (!is_over && Win32.GetMessageW(out Message message, 0, 0, 0) > 0)
      {
         switch (message.id)
         {
            case WindowMessage.MOUSE_MOVE:
               target = target_at(message.point);
               Win32.SetCursor(Win32.LoadCursorW(0, target is null ? InputCode.CURSOR_NO : InputCode.CURSOR_HAND));
               break;

            case WindowMessage.LEFT_UP:
               place = message.point;
               target = target_at(place);
               is_over = true;
               break;

            case WindowMessage.KEY_DOWN when message.w == InputCode.KEY_ESCAPE:
            case WindowMessage.RIGHT_DOWN:
               target = null;
               is_over = true;
               break;

            default:
               Win32.DispatchMessageW(message);
               break;
         }

         // Another window took the mouse: nothing is carried any more.
         if (!is_over && Win32.GetCapture() != from.handle)
         {
            target = null;
            is_over = true;
         }
      }

      Win32.ReleaseCapture();
      target?.take_carried(carried, place);
   }

   private static ICarryTarget? target_at(Point place)
   {
      nint under = Win32.WindowFromPoint(place);
      return under != 0 && Element.find_owner(under) is ICarryTarget { takes_carried: true } found ? found : null;
   }
}
