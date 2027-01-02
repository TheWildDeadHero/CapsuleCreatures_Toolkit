using System.Collections.Concurrent;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Agate.App.Native;

namespace Agate.App.Controls;

/// <summary>
/// Passes the system's messages on, and runs work given to the user interface's thread: what is awaited goes on there.
/// </summary>
internal sealed unsafe class MessageLoop : SynchronizationContext
{
   private static readonly ConcurrentQueue<Action> work = [];
   private static readonly Dictionary<nint, Action> timers = [];

   /// <summary>What waits for the left button to be released.</summary>
   private static Action? after_click;

   /// <summary>When and where the left button last went down.</summary>
   private static (uint time, Point point) last_press;

   /// <summary>Whether a press right after the last one, in the same place, is to be left out.</summary>
   private static bool leaves_second_out;

   /// <summary>Whether a press was left out and its release is still to come.</summary>
   private static bool is_left_out;

   /// <summary>The window that is told of new work.</summary>
   private static nint worker;

   /// <summary>Makes a window the one that runs the work: it calls <see cref="run_work"/> when told.</summary>
   public static void start(Window window)
   {
      worker = window.handle;
      SetSynchronizationContext(new MessageLoop());
   }

   /// <summary>Runs something after the message being handled, on the user interface's thread.</summary>
   public static void later(Action action)
   {
      work.Enqueue(action);
      Win32.PostMessageW(worker, WindowMessage.RUN_WORK, 0, 0);
   }

   /// <summary>Runs something once the left button is up, and keeps the second press of a double click away from what
   /// that puts under the mouse: a list just opened would close again.</summary>
   public static void after_this_click(Action action)
   {
      if (is_left_held)
      {
         after_click = action;
         return;
      }

      leaves_second_out = true;
      later(action);
   }

   /// <summary>Runs the work that waits.</summary>
   public static void run_work()
   {
      while (work.TryDequeue(out Action? action))
      {
         action();
      }
   }

   /// <summary>Calls an action again and again until the timer is stopped.</summary>
   /// <returns>The timer's number.</returns>
   public static nint start_timer(TimeSpan interval, Action tick)
   {
      nint timer = Win32.SetTimer(0, 0, (uint)Math.Max(1, interval.TotalMilliseconds), &on_timer);
      timers[timer] = tick;
      return timer;
   }

   /// <summary>Stops a timer.</summary>
   public static void stop_timer(nint timer)
   {
      if (timers.Remove(timer))
      {
         Win32.KillTimer(0, timer);
      }
   }

   /// <summary>Passes a message on to the control it is for.</summary>
   /// <param name="message">The message.</param>
   /// <param name="window">The window in which Tab goes from control to control.</param>
   /// <param name="shortcuts">The keys of the window's menus, or 0.</param>
   public static void dispatch(Message message, nint window, nint shortcuts = 0)
   {
      if (belongs_to_last_click(message))
      {
         return;
      }

      pass_on(message, window, shortcuts);

      if (after_click is not null && !is_left_held)
      {
         Action action = after_click;
         after_click = null;
         after_this_click(action);
      }
   }

   private static bool is_left_held => Win32.GetKeyState(InputCode.BUTTON_LEFT) < 0;

   private static bool belongs_to_last_click(in Message message)
   {
      switch (message.id)
      {
         case WindowMessage.LEFT_DOWN or WindowMessage.LEFT_DOUBLE:
            const int NEAR = 4;
            is_left_out = leaves_second_out && message.time - last_press.time <= Win32.GetDoubleClickTime() &&
                          Math.Abs(message.point.x - last_press.point.x) <= NEAR &&
                          Math.Abs(message.point.y - last_press.point.y) <= NEAR;
            leaves_second_out = false;
            last_press = (message.time, message.point);
            return is_left_out;

         case WindowMessage.LEFT_UP when is_left_out:
            is_left_out = false;
            return true;

         default:
            return false;
      }
   }

   private static void pass_on(Message message, nint window, nint shortcuts)
   {
      Element? target = Element.find_owner(message.window);

      // A click beside the offered words takes them away.
      if (message.id is WindowMessage.LEFT_DOWN or WindowMessage.RIGHT_DOWN or WindowMessage.FRAME_LEFT_DOWN &&
          target is not WordList)
      {
         WordList.open_list?.hide();
      }

      switch (message.id)
      {
         // Older systems send the wheel to the control with the keyboard; it belongs to the one under the mouse.
         case WindowMessage.MOUSE_WHEEL when Win32.WindowFromPoint(message.point) is var under and not 0 &&
                                             Element.find_owner(under) is not null:
            message.window = under;
            break;

         case WindowMessage.MOUSE_MOVE:
            target?.see_mouse(message);
            break;

         case WindowMessage.KEY_DOWN when target?.press_key((int)message.w) == true:
            return;

         case WindowMessage.ALT_KEY_DOWN when target?.press_key((int)message.w | InputCode.WITH_ALT) == true:
            return;

         // A box of several lines keeps all keys to itself, so Escape would not reach the dialog.
         case WindowMessage.KEY_DOWN when message.w == InputCode.KEY_ESCAPE && DialogWindow.open_dialog is not null &&
                                          target is CodeBox or TextBox { is_multiline: true }:
            DialogWindow.open_dialog.refuse();
            return;
      }

      // While text is typed, Ctrl+Z takes back the typing.
      bool is_text_undo = message.id == WindowMessage.KEY_DOWN && message.w == 'Z' &&
                          target is TextBox { can_undo_typing: true };

      if (shortcuts != 0 && !is_text_undo && Win32.TranslateAcceleratorW(window, shortcuts, message) != 0)
      {
         return;
      }

      nint focused = Win32.GetFocus();

      if (Win32.IsDialogMessageW(window, message) == 0)
      {
         Win32.TranslateMessage(message);
         Win32.DispatchMessageW(message);
      }
      else if (message.id == WindowMessage.KEY_DOWN && message.w == InputCode.KEY_TAB &&
               Win32.GetFocus() is var now && now != focused)
      {
         ScrollPane.reveal(now);
      }
   }

   /// <inheritdoc/>
   public override void Post(SendOrPostCallback action, object? state) => later(() => action(state));

   /// <inheritdoc/>
   public override void Send(SendOrPostCallback action, object? state) => action(state);

   /// <inheritdoc/>
   public override SynchronizationContext CreateCopy() => this;

   [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
   private static void on_timer(nint window, uint message, nint timer, uint time)
   {
      try
      {
         timers.GetValueOrDefault(timer)?.Invoke();
      }
      catch (Exception problem)
      {
         // An exception cannot travel through the system's code.
         Program.fail(problem);
      }
   }
}
