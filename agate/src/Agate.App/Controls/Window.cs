using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Agate.App.Native;
using Agate.Painting;

namespace Agate.App.Controls;

/// <summary>
/// A window of the application's own, at the top or inside another one. It passes its controls' notifications on to
/// them, and lays itself out again whenever its size changes.
/// </summary>
internal abstract unsafe class Window : Element
{
   private const string CLASS_NAME = "ProjectAgate";

   private static bool is_registered;

   /// <summary>The window being created: its first messages arrive before its handle is known.</summary>
   private static Window? being_created;

   /// <summary>Creates a window inside another one.</summary>
   /// <param name="parent">The window it is in.</param>
   /// <param name="style">Styles besides those every inner window has.</param>
   protected Window(Element parent, uint style = 0) : this(
      parent, "", WindowStyle.CHILD | WindowStyle.VISIBLE | WindowStyle.CLIP_CHILDREN | style,
      WindowStyle.EX_CONTROL_PARENT, default)
   {
   }

   /// <summary>Creates a window.</summary>
   protected Window(Element? parent, string title, uint style, uint extended_style, PixelRect at)
   {
      register();
      being_created = this;
      nint made = Win32.CreateWindowExW(extended_style, CLASS_NAME, title, style, at.x, at.y, at.w, at.h,
                                        parent?.handle ?? 0, 0, Win32.GetModuleHandleW(0), 0);
      being_created = null;

      if (made == 0)
      {
         throw new InvalidOperationException($"cannot create a window (error {Marshal.GetLastPInvokeError()})");
      }
   }

   /// <summary>False until the window has its controls: its first size arrives while it is still being built.</summary>
   private bool is_built;
   private bool is_moving;

   /// <summary>Raised when the window goes, while everything inside it is still there.</summary>
   public event Action? ending;

   /// <summary>The size of the part inside the frame.</summary>
   public (int w, int h) inner_size
   {
      get
      {
         Win32.GetClientRect(handle, out Rect rect);
         return (rect.right, rect.bottom);
      }
   }

   /// <summary>Has a part of the window painted again, or all of it.</summary>
   public void invalidate(PixelRect? part = null)
   {
      if (part is PixelRect p)
      {
         Rect rect = new() { left = p.x, top = p.y, right = p.right, bottom = p.bottom };
         Win32.InvalidateRect(handle, &rect, 0);
      }
      else
      {
         Win32.InvalidateRect(handle, null, 0);
      }
   }

   /// <inheritdoc/>
   protected override void move(PixelRect at)
   {
      (int w, int h)? before = is_built ? inner_size : null;
      is_built = true;
      is_moving = true;
      base.move(at);
      is_moving = false;

      // Not while the system tells of the new size: windows inside windows would nest too deep, and it then leaves the
      // innermost ones without that message.
      if (inner_size is var (w, h) && before != (w, h))
      {
         arrange(w, h);
      }
   }

   /// <summary>Draws everything again after controls moved: ReactOS leaves parts of them behind.</summary>
   protected void redraw_moved(int moves_before)
   {
      if (moves != moves_before)
      {
         Win32.RedrawWindow(handle, null, 0, RedrawCode.EVERYTHING);
      }
   }

   /// <summary>Keeps the screen as it is, or shows again what is there: while many controls come and go.</summary>
   public void freeze(bool is_frozen)
   {
      send(WindowMessage.SET_REDRAW, is_frozen ? 0 : 1);

      if (!is_frozen)
      {
         Win32.RedrawWindow(handle, null, 0, RedrawCode.EVERYTHING);
      }
   }

   /// <summary>Lays a top window out for the first time, once its controls exist.</summary>
   protected void finish_building()
   {
      is_built = true;
      (int w, int h) = inner_size;
      arrange(w, h);
   }

   /// <summary>Clicks in a row the message being handled is part of: 2 for a double click.</summary>
   protected int clicks { get; private set; } = 1;

   /// <summary>Whether Shift is held.</summary>
   protected static bool is_shift_held => is_held(InputCode.KEY_SHIFT);

   /// <summary>Whether Ctrl is held.</summary>
   protected static bool is_control_held => is_held(InputCode.KEY_CONTROL);

   private static bool is_held(int key) => Win32.GetKeyState(key) < 0;

   /// <summary>Has the window told once the mouse leaves it.</summary>
   protected void watch_leaving()
   {
      if (!watches_leaving)
      {
         MouseTracking request = new()
         {
            size = (uint)sizeof(MouseTracking), flags = InputCode.TRACK_LEAVE, window = handle,
         };
         watches_leaving = Win32.TrackMouseEvent(ref request) != 0;
      }
   }

   private bool watches_leaving;

   /// <summary>Lays the controls out for a size.</summary>
   protected virtual void arrange(int w, int h)
   {
   }

   /// <summary>Handles a message.</summary>
   /// <returns>The answer, or null to have the system handle it.</returns>
   protected virtual nint? on_message(uint message, nint w, nint l) => null;

   /// <summary>The low half of a message's number: an x, or a width.</summary>
   protected static int low(nint value) => (short)(value & ushort.MaxValue);

   /// <summary>The high half of a message's number: a y, or a height.</summary>
   protected static int high(nint value) => (short)(value >> HALF & ushort.MaxValue);

   /// <summary>Bits in half of a message's number.</summary>
   private const int HALF = 16;

   private static void register()
   {
      if (is_registered)
      {
         return;
      }

      fixed (char* name = CLASS_NAME)
      {
         WindowClass description = new()
         {
            style = SystemCode.HEARS_DOUBLE_CLICKS,
            procedure = &receive,
            instance = Win32.GetModuleHandleW(0),
            cursor = Win32.LoadCursorW(0, InputCode.CURSOR_ARROW),

            // The system wants its color numbers one higher here.
            background = SystemCode.COLOR_FACE + 1,
            class_name = name,
         };
         Win32.RegisterClassW(description);
      }

      is_registered = true;
   }

   [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
   private static nint receive(nint handle, uint message, nint w, nint l)
   {
      if (Program.is_failing)
      {
         // Only the message about it is still needed.
         return Win32.DefWindowProcW(handle, message, w, l);
      }

      try
      {
         if (being_created is Window made)
         {
            being_created = null;
            made.adopt(handle);
         }

         return find(handle) is Window window && window.handle_message(message, w, l) is nint answer
            ? answer
            : Win32.DefWindowProcW(handle, message, w, l);
      }
      catch (Exception problem)
      {
         // An exception cannot travel through the system's code: this is the last place that sees it.
         Program.fail(problem);
         return 0;
      }
   }

   private nint? handle_message(uint message, nint w, nint l)
   {
      switch (message)
      {
         case WindowMessage.SIZE:
            if (is_built && !is_moving)
            {
               arrange(low(l), high(l));
            }

            return 0;

         case WindowMessage.COMMAND when l != 0 && find(l) is SystemControl control:
            control.on_command(high(w), low(w));
            return 0;

         case WindowMessage.SCROLL_ACROSS or WindowMessage.SCROLL_DOWN when l != 0:
            (find(l) as SystemControl)?.on_scroll();
            return 0;

         case WindowMessage.COLOR_STATIC when find(l) is SystemControl { text_color: uint color }:
            Win32.SetTextColor(w, color);
            Win32.SetBkMode(w, SystemCode.TRANSPARENT);
            return Win32.GetSysColorBrush(SystemCode.COLOR_FACE);

         case WindowMessage.MOUSE_LEAVE:
            watches_leaving = false;
            return on_message(message, w, l);

         case WindowMessage.LEFT_DOUBLE or WindowMessage.RIGHT_DOUBLE:
            clicks = 2;
            nint? used = on_message(message == WindowMessage.LEFT_DOUBLE ? WindowMessage.LEFT_DOWN
                                                                         : WindowMessage.RIGHT_DOWN, w, l);
            clicks = 1;
            return used;

         case WindowMessage.NOTIFY when find(((Notification*)l)->from) is SystemControl control:
            return control.on_notify(((Notification*)l)->code, l);

         case WindowMessage.DESTROY:
            ending?.Invoke();
            nint? answer = on_message(message, w, l);
            forget_children();
            forget();
            return answer ?? 0;

         default:
            return on_message(message, w, l);
      }
   }
}
