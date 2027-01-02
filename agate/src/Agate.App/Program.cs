using System.Runtime.InteropServices;
using Agate.App.Controls;
using Agate.App.Native;
using Agate.App.Views;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;

namespace Agate.App;

/// <summary>Starts the application and passes the system's messages on.</summary>
internal static class Program
{
   private const int CRASHED = 1;

   /// <summary>Where the reason of a crash is written.</summary>
   private static string log_path => Path.Combine(
      Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "CapsuleCreatures",
      "agate-errors.log");

   /// <summary>Whether the application ends because of a problem.</summary>
   public static bool is_failing { get; private set; }

   /// <summary>Writes down why the application cannot go on, says so, and ends it.</summary>
   public static void fail(Exception problem)
   {
      if (is_failing)
      {
         // The first problem is the one that says something.
         return;
      }

      is_failing = true;
      string where = log_path;

      try
      {
         Directory.CreateDirectory(Path.GetDirectoryName(where)!);
         File.AppendAllText(where, $"{DateTime.Now:s} {problem}{Environment.NewLine}");
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         where = $"not written: {e.Message}";
      }

      Win32.MessageBoxW(Dialogs.top_window, $"{problem.Message}\n\nDetails: {where}", Studio.NAME,
                        DialogCode.ICON_ERROR | DialogCode.COMES_TO_FRONT | DialogCode.STAYS_IN_FRONT);
      Environment.Exit(CRASHED);
   }

   [STAThread]
   private static void Main(string[] arguments)
   {
      try
      {
         run(arguments.FirstOrDefault());
      }
      catch (Exception problem)
      {
         fail(problem);
      }
   }

   private static void run(string? file)
   {
      Win32.InitCommonControlsEx(new CommonControls
      {
         size = (uint)Marshal.SizeOf<CommonControls>(), classes = SystemCode.COMMON_CLASSES,
      });
      UserSettings settings = UserSettings.of_user;

      // Before the first use the user chooses how the program looks.
      if (StudioViews.chosen(settings, View.APPLICATION) is null && !ViewChoice.ask_first(settings))
      {
         return;
      }

      MainWindow window = new(new Studio(settings));
      Win32.ShowWindow(window.handle, ShowMode.SHOW);

      if (file is not null)
      {
         window.open(file);
      }

      while (Win32.GetMessageW(out Message message, 0, 0, 0) > 0)
      {
         window.dispatch(message);
      }
   }
}
