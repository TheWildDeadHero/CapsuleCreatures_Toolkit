using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Engine;

namespace Jade.Core.Builds;

/// <summary>Finds the programs a build needs, and the emulators that start its result.</summary>
internal static partial class BuildTools
{
   /// <summary>The variable that says how many files CMake compiles at once.</summary>
   private const string JOBS = "CMAKE_BUILD_PARALLEL_LEVEL";

   private const string PATH = "PATH";
   private const string DEVKITPRO = "DEVKITPRO";
   private const string DEVKITPRO_FOLDER = "/opt/devkitpro";
   private const string DEVKITPRO_ON_WINDOWS = "C:/devkitPro";
   private const string MSYS2 = "C:/msys64";
   private const string KOS_SCRIPT = "/opt/toolchains/dc/kos/environ.sh";
   private const string GBA_EMULATOR = "CAPSULE_GBA_EMULATOR";
   private const string DREAMCAST_EMULATOR = "CAPSULE_DC_EMULATOR";
   private const string NOCASH = "NO$GBA.EXE";

   private static readonly Version oldest_cmake = new(3, 24);
   private static readonly TimeSpan version_limit = TimeSpan.FromSeconds(20);
   private static readonly string[] compilers = ["c++", "g++", "clang++", "cl"];
   private static readonly string[] nocash_folders = ["no$gba", "nocash", "NO$GBA"];

   private static readonly string[] mgba_places =
   [
      "/Applications/mGBA.app/Contents/MacOS/mGBA", "C:/Program Files/mGBA/mGBA.exe",
      "C:/Program Files (x86)/mGBA/mGBA.exe",
   ];

   private static readonly string[] mgba_builds =
      ["mgba/build/qt/mgba-qt", "mgba/build/mgba-qt", "mgba/build/qt/mGBA.exe", "mgba/build/mGBA.exe"];

   /// <summary>What a build needs in its environment, besides this program's own.</summary>
   public static Dictionary<string, string> environment(BuildTarget target)
   {
      Dictionary<string, string> found = [];

      if (variable(JOBS) is null)
      {
         found[JOBS] = Environment.ProcessorCount.ToString(CultureInfo.InvariantCulture);
      }

      // On Windows the compiler comes from MSYS2 unless one is on the search path.
      if (target.run_kind == RunKind.Native && OperatingSystem.IsWindows() && Programs.find("gcc") is null)
      {
         string root = variable("MSYS2_ROOT") ?? MSYS2;
         List<string> folders = new[] { "ucrt64/bin", "usr/bin" }.Select(folder => Path.Combine(root, folder))
                                                                .Where(Directory.Exists).ToList();

         if (folders.Count > 0)
         {
            found[PATH] = string.Join(Path.PathSeparator, folders.Append(variable(PATH) ?? ""));
         }
      }

      return found;
   }

   /// <summary>What is missing on this computer to build for a target.</summary>
   public static List<string> missing(BuildTarget target)
   {
      List<string> found = [];

      if (cmake_problem() is string cmake)
      {
         found.Add(cmake);
      }

      switch (target.run_kind)
      {
         case RunKind.Native when OperatingSystem.IsWindows():
            string? path = environment(target).GetValueOrDefault(PATH);
            found.AddRange(new[] { ("ninja", "Ninja"), ("gcc", "MSYS2's UCRT64 gcc"), ("g++", "MSYS2's UCRT64 g++") }
                           .Where(tool => Programs.find(tool.Item1, path) is null)
                           .Select(tool => $"{tool.Item2} ({tool.Item1} on PATH or in {MSYS2}/ucrt64/bin)"));
            break;

         case RunKind.Native:
            string? named = variable("CXX")?.Split(' ')[0];

            if (!compilers.Append(named).OfType<string>().Any(tool => Programs.find(tool) is not null))
            {
               found.Add($"a C++20 compiler ({string.Join(", ", compilers)} on PATH, or CXX)");
            }

            break;

         case RunKind.Gba:
            string kit = devkitpro;
            string arm = variable("DEVKITARM") ?? Path.Combine(kit, "devkitARM");
            string library = variable("LIBGBA") ?? Path.Combine(kit, "libgba");
            string tools = Path.Combine(kit, "tools", "bin");

            if (!has_program(Path.Combine(arm, "bin", "arm-none-eabi-g++")))
            {
               found.Add($"devkitARM (looked in {arm}; set {DEVKITPRO})");
            }

            if (!File.Exists(Path.Combine(library, "lib", "libgba.a")))
            {
               found.Add($"libgba (looked in {library}; set LIBGBA)");
            }

            if (!has_program(Path.Combine(tools, "gbafix")))
            {
               found.Add($"gbafix (looked in {tools})");
            }

            break;

         case RunKind.Dreamcast when variable("KOS_ENVIRON") is var given && !File.Exists(given ?? KOS_SCRIPT):
            found.Add($"KallistiOS (no {given ?? KOS_SCRIPT}; set KOS_ENVIRON)");
            break;
      }

      return found;
   }

   /// <summary>The folder of devkitPro if the engine would not find it by itself, or null.</summary>
   public static string? unusual_devkitpro =>
      variable(DEVKITPRO) is null && devkitpro != DEVKITPRO_FOLDER ? PathText.unified(devkitpro) : null;

   /// <summary>The command that starts a target's result, without the result's path; null: no emulator was found.
   /// </summary>
   public static IReadOnlyList<string>? starter(BuildTarget target)
   {
      return target.run_kind switch
      {
         RunKind.Gba => gba_emulator(),
         RunKind.Dreamcast => dreamcast_emulator(),
         _ => [],
      };
   }

   /// <summary>What to do when no emulator was found.</summary>
   public static string emulator_advice(BuildTarget target)
   {
      return target.run_kind == RunKind.Gba
         ? $"no GBA emulator found: install mGBA (or No$GBA), or set {GBA_EMULATOR} to the emulator's command"
         : $"no Dreamcast emulator found: install Flycast, or set {DREAMCAST_EMULATOR} to the emulator's command";
   }

   /// <summary>The command of an emulator the user picked; a Windows program runs in Wine elsewhere.</summary>
   public static IReadOnlyList<string> command_of(string program)
   {
      bool needs_wine = !OperatingSystem.IsWindows() && program.EndsWith(".exe", StringComparison.OrdinalIgnoreCase);
      return needs_wine ? ["wine", program] : [program];
   }

   private static string devkitpro
   {
      get
      {
         string? given = variable(DEVKITPRO);
         return given is not null && Directory.Exists(given) ? given
            : OperatingSystem.IsWindows() && !Directory.Exists(DEVKITPRO_FOLDER) &&
               Directory.Exists(DEVKITPRO_ON_WINDOWS)
               ? DEVKITPRO_ON_WINDOWS
               : given ?? DEVKITPRO_FOLDER;
      }
   }

   private static string? cmake_problem()
   {
      string wanted = $"CMake {oldest_cmake} or newer";

      if (Programs.find("cmake") is not string cmake)
      {
         return $"{wanted} (cmake on PATH)";
      }

      string said = "";

      try
      {
         said = Programs.run([cmake, "--version"], version_limit).output;
      }
      catch (DocumentError)
      {
         // Without an answer the version stays unknown.
      }

      Match version = version_number().Match(said);
      return version.Success && Version.Parse(version.Value) >= oldest_cmake ? null
         : $"{wanted} (found {(version.Success ? version.Value : "unknown")})";
   }

   private static IReadOnlyList<string>? gba_emulator()
   {
      if (variable(GBA_EMULATOR) is string given)
      {
         return CommandText.split(given);
      }

      if (on_path("mgba-qt", "mgba", "mGBA") is string program)
      {
         return [program];
      }

      if (flatpak("io.mgba.mGBA") is { } packed)
      {
         return packed;
      }

      return mgba_places.Concat(in_workspace(mgba_builds)).FirstOrDefault(File.Exists) is string known
         ? [known]
         : nocash();
   }

   private static IReadOnlyList<string>? dreamcast_emulator()
   {
      return variable(DREAMCAST_EMULATOR) is string given ? CommandText.split(given)
         : on_path("flycast", "redream", "lxdream") is string program ? [program]
         : flatpak("org.flycast.Flycast");
   }

   private static IReadOnlyList<string>? nocash()
   {
      string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
      string? found = new[] { variable("CAPSULE_NOCASH_GBA"), Programs.find(NOCASH) }.OfType<string>()
         .Concat(in_workspace(nocash_folders.Select(folder => $"{folder}/{NOCASH}")))
         .Concat(nocash_folders.Select(folder => Path.Combine(home, ".wine", "drive_c", folder, NOCASH)))
         .FirstOrDefault(File.Exists);
      return found is null ? null
         : OperatingSystem.IsWindows() ? [found]
         : Programs.find("wine") is string wine ? [wine, found]
         : null;
   }

   private static IReadOnlyList<string>? flatpak(string app)
   {
      string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
      bool is_installed = Programs.find("flatpak") is not null &&
                          new[] { "/var/lib/flatpak/app", Path.Combine(home, ".local/share/flatpak/app") }
                             .Any(folder => Directory.Exists(Path.Combine(folder, app)));
      return is_installed ? ["flatpak", "run", app] : null;
   }

   /// <summary>Paths in the folder the engine and the toolkit are side by side in.</summary>
   private static IEnumerable<string> in_workspace(IEnumerable<string> paths)
   {
      string? workspace = Path.GetDirectoryName(Path.GetDirectoryName(EngineFolder.path));
      return workspace is null ? [] : paths.Select(path => Path.Combine(workspace, path));
   }

   private static string? on_path(params string[] names) => names.Select(name => Programs.find(name)).OfType<string>()
                                                                 .FirstOrDefault();

   private static bool has_program(string path) => File.Exists(path) || File.Exists(path + ".exe");

   private static string? variable(string name) => Environment.GetEnvironmentVariable(name) is { Length: > 0 } value
      ? value
      : null;

   [GeneratedRegex(@"\d+\.\d+")]
   private static partial Regex version_number();
}
