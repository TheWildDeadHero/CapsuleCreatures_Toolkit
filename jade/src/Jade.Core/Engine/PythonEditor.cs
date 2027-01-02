using Jade.Core.Documents;

namespace Jade.Core.Engine;

/// <summary>
/// The Python editor and the Python that runs it. Plugins are Python code: what they declare is asked of them, and
/// their own panels open in the Python editor.
/// </summary>
internal static class PythonEditor
{
   /// <summary>The environment variable that names the toolkit's folder, or the folder of the prebuilt
   /// editor.</summary>
   public const string VARIABLE = "CAPSULE_TOOLKIT";

   private const string LAUNCHER = "toolkit/env.py";
   private const string SOURCES = "editor";
   private const string PACKAGE = "capsule_studio/__init__.py";
   private const string PREBUILT_SOURCES = "_internal/toolkit/editor";
   private const string PREBUILT_PROGRAM = "capsule-studio";

   private static readonly IReadOnlyList<string> pythons = OperatingSystem.IsWindows()
      ? ["py", "python", "python3"]
      : ["python3", "python"];

   /// <summary>What to do when the Python editor is missing.</summary>
   public static string advice =>
      $"The Python editor was not found: put it beside this program, or set {VARIABLE} to its folder.";

   /// <summary>The Python editor's folder, or null when there is none.</summary>
   public static string? folder
   {
      get
      {
         List<string> places = [];

         if (Environment.GetEnvironmentVariable(VARIABLE) is { Length: > 0 } named)
         {
            places.Add(named);
         }

         for (string? place = AppContext.BaseDirectory; place is not null; place = Path.GetDirectoryName(place))
         {
            places.Add(place);
            places.Add(Path.Combine(place, "toolkit"));
         }

         return places.FirstOrDefault(place => has_sources(place) || is_prebuilt(place));
      }
   }

   /// <summary>The folder of the Python editor's sources, or null.</summary>
   public static string? sources => folder is not string found ? null
      : Path.Combine(found, is_prebuilt(found) ? PREBUILT_SOURCES : SOURCES);

   /// <summary>The command that starts one of the Python editor's tools.</summary>
   /// <param name="tool">The tool, such as "capsule-studio" or "plugin-panel".</param>
   /// <param name="arguments">Its arguments.</param>
   /// <exception cref="DocumentError">There is no Python editor or no Python.</exception>
   public static List<string> tool(string tool, params IReadOnlyList<string> arguments)
   {
      string found = folder ?? throw new DocumentError(advice);
      return is_prebuilt(found)
         ? [prebuilt_program(found), tool, .. arguments]
         : [.. python(), Path.Combine(found, LAUNCHER), "run", tool, .. arguments];
   }

   /// <summary>The command that runs a Python script: with the application's own Python, when it has one.</summary>
   /// <exception cref="DocumentError">There is no Python.</exception>
   public static List<string> script(string path, params IReadOnlyList<string> arguments)
   {
      if (ShippedPython.program is not null || folder is not string found)
      {
         return [.. python(), path, .. arguments];
      }

      if (is_prebuilt(found))
      {
         return [prebuilt_program(found), path, .. arguments];
      }

      // The editor's own environment has the packages it needs, once it has run.
      string environment = Environment.GetEnvironmentVariable("CAPSULE_STUDIO_VENV") is { Length: > 0 } named ? named
         : Path.Combine(found, ".venv");
      string own = Path.Combine(environment, OperatingSystem.IsWindows() ? "Scripts/python.exe" : "bin/python");
      return File.Exists(own) ? [own, path, .. arguments] : [.. python(), path, .. arguments];
   }

   private static List<string> python()
   {
      if (ShippedPython.program is string shipped)
      {
         return [shipped];
      }

      string found = pythons.Select(name => Programs.find(name)).FirstOrDefault(path => path is not null) ??
                     throw new DocumentError("Python 3.10 or later is needed to run plugins");
      return Path.GetFileNameWithoutExtension(found) == "py" ? [found, "-3"] : [found];
   }

   private static bool has_sources(string place)
   {
      return File.Exists(Path.Combine(place, SOURCES, PACKAGE)) && File.Exists(Path.Combine(place, LAUNCHER));
   }

   private static bool is_prebuilt(string place) => File.Exists(Path.Combine(place, PREBUILT_SOURCES, PACKAGE));

   private static string prebuilt_program(string place)
   {
      return Path.Combine(place, PREBUILT_PROGRAM + (OperatingSystem.IsWindows() ? ".exe" : ""));
   }
}
