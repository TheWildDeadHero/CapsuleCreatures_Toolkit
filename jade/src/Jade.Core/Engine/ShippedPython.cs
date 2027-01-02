namespace Jade.Core.Engine;

/// <summary>
/// The Python that comes with the application, in the folder "python" beside it (packaging/complete_editor.py puts it
/// there). Without one, as in a build from the sources, the computer's own Python is used.
/// </summary>
internal static class ShippedPython
{
   private const string FOLDER = "python";
   private const string PATH = "PATH";

   /// <summary>The first version of Windows its programs start on. ReactOS says it is an older one.</summary>
   private const int WINDOWS = 10;

   private static readonly string place = Path.Combine(AppContext.BaseDirectory, FOLDER);

   /// <summary>Its program, or null when there is none or this system is too old for it.</summary>
   public static string? program => OperatingSystem.IsWindows() && !OperatingSystem.IsWindowsVersionAtLeast(WINDOWS)
      ? null
      : program_in(place);

   /// <summary>The program of a shipped Python, or null.</summary>
   /// <param name="folder">Its folder.</param>
   public static string? program_in(string folder)
   {
      string found = Path.Combine(folder, OperatingSystem.IsWindows() ? "python.exe" : "bin/python3");
      return File.Exists(found) ? found : null;
   }

   /// <summary>Makes programs find this Python before others: a game's build looks for one.</summary>
   /// <param name="environment">What a program is started with.</param>
   /// <param name="python">The Python's program, or null for none.</param>
   public static void put_first(IDictionary<string, string?> environment, string? python)
   {
      if (python is not null)
      {
         string folder = Path.GetDirectoryName(python)!;
         environment[PATH] = environment.TryGetValue(PATH, out string? others) && others is { Length: > 0 }
            ? folder + Path.PathSeparator + others
            : folder;
      }
   }
}
