using Agate.App.Native;

namespace Agate.App.Controls;

/// <summary>The control that has the keyboard. It gets it back at the end, after a dialog was in front.</summary>
internal readonly struct KeyboardPlace : IDisposable
{
   private readonly nint control;

   private KeyboardPlace(nint control) => this.control = control;

   /// <summary>Notes the control that has the keyboard now.</summary>
   public static KeyboardPlace keep() => new(Win32.GetFocus());

   /// <summary>Whether the control is still there and can have the keyboard.</summary>
   public bool can_return =>
      control != 0 && Win32.IsWindowVisible(control) != 0 && Win32.IsWindowEnabled(control) != 0;

   /// <summary>Gives the keyboard back, if the control can have it.</summary>
   public void Dispose()
   {
      if (can_return)
      {
         Win32.SetFocus(control);
      }
   }
}
