using System.Runtime.InteropServices;
using System.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;

namespace Jade.App;

/// <summary>Only for the trial: notes where the keyboard is.</summary>
internal static partial class TrialLog
{
   [StructLayout(LayoutKind.Sequential)]
   private struct ThreadWindows
   {
      public int size, flags;
      public nint active, focus, capture, menu, move, caret;
      public int left, top, right, bottom;
   }

   [LibraryImport("user32.dll")]
   private static partial nint GetForegroundWindow();

   [LibraryImport("user32.dll")]
   private static partial int GetGUIThreadInfo(int thread, ref ThreadWindows found);

   [LibraryImport("user32.dll", EntryPoint = "GetClassNameW")]
   private static unsafe partial int GetClassName(nint window, char* text, int length);

   [LibraryImport("kernel32.dll")]
   private static partial int GetCurrentThreadId();

   private static readonly string path = Path.Combine(
      Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "CapsuleCreatures", "trial.log");

   private static string last = "";

   private static unsafe string name(nint window)
   {
      char* text = stackalloc char[200];
      return new string(text, 0, GetClassName(window, text, 200));
   }

   private static void note(string text) =>
      File.AppendAllText(path, $"{DateTime.Now:HH:mm:ss.fff} {text}\n");

   public static void watch(Window window)
   {
      UIElement root = window.Content;
      root.AddHandler(UIElement.KeyDownEvent, new KeyEventHandler((_, e) =>
         note($"   key {e.Key} at {e.OriginalSource.GetType().Name} handled {e.Handled}")), true);
      root.PreviewKeyDown += (_, e) => note($"   before key {e.Key}");
      window.Activated += (_, e) => note($"   activated {e.WindowActivationState}");
      DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(200) };
      timer.Tick += (_, _) =>
      {
         ThreadWindows found = new() { size = Marshal.SizeOf<ThreadWindows>() };
         GetGUIThreadInfo(GetCurrentThreadId(), ref found);
         object? focused = window.Content.XamlRoot is XamlRoot place ? FocusManager.GetFocusedElement(place) : null;
         string now = $"front {name(GetForegroundWindow())}, active {name(found.active)}, focus {name(found.focus)}, " +
                      $"menu {found.menu != 0}, element {focused?.GetType().Name}";

         if (now != last)
         {
            last = now;
            note(now);
         }
      };
      timer.Start();
   }
}
