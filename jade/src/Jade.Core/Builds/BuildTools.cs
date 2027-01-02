using System.Globalization;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Packages;

namespace Jade.Core.Builds;

/// <summary>What starts a built game.</summary>
/// <param name="command">The program and its arguments; empty: the game starts itself.</param>
/// <param name="arguments">What follows; <see cref="FILE"/> stands for the game.</param>
internal sealed record GameStarter(IReadOnlyList<string> command, IReadOnlyList<string> arguments)
{
   /// <summary>Stands for the built game in the arguments.</summary>
   public const string FILE = "{file}";

   /// <summary>A command the game comes last in.</summary>
   public GameStarter(IReadOnlyList<string> command) : this(command, [FILE])
   {
   }

   /// <summary>The whole command that starts a game.</summary>
   public IReadOnlyList<string> starting(string game)
   {
      return [.. command, .. arguments.Select(word => word.Replace(FILE, game, StringComparison.Ordinal))];
   }
}

/// <summary>
/// Finds what a target package needs on this computer: the programs of its toolchain, and the emulators that start its
/// result. The Python editor does the same in peridot/target_packages/hosts.py.
/// </summary>
internal static partial class BuildTools
{
   /// <summary>The variable that says how many files CMake compiles at once.</summary>
   private const string JOBS = "CMAKE_BUILD_PARALLEL_LEVEL";

   private const string PATH = "PATH";
   private const string FLATPAK = "flatpak";
   private const string WINE = "wine";
   private const string EXE = ".exe";

   private static readonly TimeSpan version_limit = TimeSpan.FromSeconds(20);
   private static readonly string[] flatpak_folders = ["/var/lib/flatpak/app", "{home}/.local/share/flatpak/app"];

   /// <summary>An emulator of a package that this computer has.</summary>
   /// <param name="starter">How it starts a game.</param>
   /// <param name="missing_files">What the user still has to name for it, such as a console's BIOS.</param>
   private sealed record FoundEmulator(GameStarter starter, IReadOnlyList<string> missing_files);

   /// <summary>What a build needs in its environment, besides this program's own.</summary>
   public static Dictionary<string, string> environment(BuildTarget target)
   {
      Dictionary<string, string> found = [];

      if (variable(JOBS) is null)
      {
         found[JOBS] = Environment.ProcessorCount.ToString(CultureInfo.InvariantCulture);
      }

      // A package may bring folders for the search path, unless a program is on it already.
      if (target.package.toolchain.child("path")?.child(TargetPackages.system) is { } added &&
          !(added.text("unless") is string program && Programs.find(program) is not null))
      {
         Dictionary<string, string> names = names_of(target.package);
         List<string> folders = words(added, "folders").Select(folder => expanded(folder, names)).OfType<string>()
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
      Dictionary<string, string> names = names_of(target.package);
      string? path = environment(target).GetValueOrDefault(PATH);
      List<string> found = [];

      foreach (JsonObject part in (target.package.toolchain.array("requires") ?? []).objects())
      {
         if (part.array("hosts") is { } systems && !systems.Contains(TargetPackages.system))
         {
            continue;
         }

         if (program_problem(part, path) is not string problem ||
             words(part, "files").Any(file => existing(file, names) is not null))
         {
            continue;
         }

         string version = part.text("min_version") is string oldest ? $" {oldest} or newer" : "";

         // A hint may name places, so that the user sees where this computer was searched.
         string hint = place_name().Replace(part.text("hint") ?? "",
            match => names.GetValueOrDefault(match.Groups[1].Value, match.Value));
         string why = problem.Length > 0 ? problem : hint;
         found.Add(part.text("name") + version + (why.Length > 0 ? $" ({why})" : ""));
      }

      return found;
   }

   /// <summary>The CMake variables a target's package sets on this system.</summary>
   public static List<KeyValuePair<string, string>> definitions(BuildTarget target)
   {
      Dictionary<string, string> names = names_of(target.package);
      JsonObject given = target.package.toolchain.child("definitions") ?? [];
      JsonObject wanted = new(given.child(TargetPackage.ANY_SYSTEM) ?? []);

      foreach ((string key, object? value) in given.child(TargetPackages.system) ?? [])
      {
         wanted[key] = value;
      }

      return wanted.Select(entry => (entry.Key, value: filled((string)entry.Value!, names, PathText.unified)))
                   .Where(entry => entry.value is not null)
                   .Select(entry => KeyValuePair.Create(entry.Key, entry.value!)).ToList();
   }

   /// <summary>What starts a target's result; null: no emulator was found that can start now.</summary>
   public static GameStarter? starter(BuildTarget target)
   {
      return target.is_native ? new GameStarter([])
         : emulators(target.package) is [{ missing_files.Count: 0 } first, ..] ? first.starter
         : null;
   }

   /// <summary>What to do when <see cref="starter"/> found nothing.</summary>
   public static string emulator_advice(BuildTarget target)
   {
      if (emulators(target.package) is [FoundEmulator first, ..])
      {
         return $"{Path.GetFileName(first.starter.command[^1])} needs a file of yours: set " +
                string.Join("; ", first.missing_files);
      }

      JsonObject run = target.package.run;
      string names = string.Join(" or ", emulators_of(target.package).Select(emulator => emulator.text("name")));
      string text = run.text("note") ?? $"no emulator for {target.package.name} found: install {names}";
      return text + (run.text("env") is string named ? $", or set {named} to the emulator's command" : "");
   }

   /// <summary>How an emulator the user picked starts a game; a Windows program runs in Wine elsewhere.</summary>
   public static GameStarter starter_of(string program)
   {
      bool needs_wine = !OperatingSystem.IsWindows() && program.EndsWith(EXE, StringComparison.OrdinalIgnoreCase);
      return new GameStarter(needs_wine ? [WINE, program] : [program]);
   }

   // -- places ----------------------------------------------------------------------------------------------------

   /// <summary>What the {names} in a package stand for on this computer. A location that is not found keeps its first
   /// usual place, for messages.</summary>
   private static Dictionary<string, string> names_of(TargetPackage package)
   {
      Dictionary<string, string> names = new()
      {
         ["home"] = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),
      };

      // The engine and the toolkit are in one folder, and that folder in the workspace.
      if (Path.GetDirectoryName(Path.GetDirectoryName(EngineFolder.path)) is string workspace)
      {
         names["workspace"] = workspace;
      }

      foreach ((string name, object? value) in package.toolchain.child("locations") ?? [])
      {
         JsonObject location = (JsonObject)value!;
         string? given = location.text("env") is string named ? variable(named) : null;

         // Earlier locations may be part of later ones ({devkitpro}/devkitARM).
         IEnumerable<string> usual = of_system(location.child("default")!).Select(place => expanded(place, names))
                                                                          .OfType<string>();

         // The user's own variable counts even when nothing is there: the compiler uses it too. On Windows the usual
         // places follow, because devkitPro's installer sets paths that only its own shell knows (/opt/devkitpro).
         List<string> places = given is null ? usual.ToList()
            : OperatingSystem.IsWindows() ? [native(given), .. usual]
            : [native(given)];

         if (places.Count > 0)
         {
            names[name] = places.FirstOrDefault(Path.Exists) ?? places[0];
         }
      }

      return names;
   }

   /// <summary>A package's list for this system, then the one for every system.</summary>
   private static IEnumerable<string> of_system(JsonObject table)
   {
      return words(table, TargetPackages.system).Concat(words(table, TargetPackage.ANY_SYSTEM));
   }

   private static IEnumerable<string> words(JsonObject from, string key) => (from.array(key) ?? []).OfType<string>();

   /// <summary>A text with its {names} filled in, or null when one is unknown.</summary>
   private static string? filled(string text, Dictionary<string, string> names, Func<string, string> written)
   {
      return place_name().Matches(text).All(match => names.ContainsKey(match.Groups[1].Value))
         ? place_name().Replace(text, match => written(names[match.Groups[1].Value]))
         : null;
   }

   private static string? expanded(string place, Dictionary<string, string> names)
   {
      return filled(place, names, name => name) is string path ? native(path) : null;
   }

   /// <summary>A path as this system writes it.</summary>
   private static string native(string path)
   {
      return Path.TrimEndingDirectorySeparator(path.Replace(Path.AltDirectorySeparatorChar,
                                                            Path.DirectorySeparatorChar));
   }

   /// <summary>The file at a package's place, or null. On Windows a program's ending may be left out.</summary>
   private static string? existing(string place, Dictionary<string, string> names)
   {
      string? path = expanded(place, names);
      return File.Exists(path) ? path
         : OperatingSystem.IsWindows() && File.Exists(path + EXE) ? path + EXE
         : null;
   }

   // -- programs --------------------------------------------------------------------------------------------------

   /// <summary>What is wrong with a program a build needs: null when one will do, empty when there is none, or the
   /// version that is too old.</summary>
   private static string? program_problem(JsonObject part, string? path)
   {
      // The user's own choice (CXX) may have arguments after the program.
      string? given = part.text("env") is string named
         ? variable(named)?.Split(' ', StringSplitOptions.RemoveEmptyEntries).FirstOrDefault()
         : null;
      List<string> found = new[] { given }.OfType<string>().Concat(words(part, "programs"))
                                          .Select(program => Programs.find(program, path)).OfType<string>().ToList();

      if (found.Count == 0)
      {
         return "";
      }

      if (part.text("min_version") is not string oldest)
      {
         return null;
      }

      Version? newest = found.Select(version_of).Max();
      return newest >= Version.Parse(oldest) ? null : $"found {newest?.ToString() ?? "unknown"}";
   }

   private static Version? version_of(string program)
   {
      try
      {
         Match version = version_number().Match(Programs.run([program, "--version"], version_limit).output);
         return version.Success ? Version.Parse(version.Value) : null;
      }
      catch (DocumentError)
      {
         // Without an answer the version stays unknown.
         return null;
      }
   }

   // -- emulators -------------------------------------------------------------------------------------------------

   private static IEnumerable<JsonObject> emulators_of(TargetPackage package)
   {
      return (package.run.array("emulators") ?? []).objects();
   }

   /// <summary>The emulators of a package this computer has, the one to use first.</summary>
   private static List<FoundEmulator> emulators(TargetPackage package)
   {
      Dictionary<string, string> names = names_of(package);
      List<FoundEmulator> found = [];

      if (package.run.text("env") is string named && variable(named) is string whole)
      {
         found.Add(new FoundEmulator(new GameStarter(CommandText.split(whole)), []));
      }

      foreach (JsonObject emulator in emulators_of(package))
      {
         if (command_of(emulator, names) is not { } command)
         {
            continue;
         }

         IReadOnlyList<string> arguments = emulator.array("arguments") is null ? [GameStarter.FILE]
            : words(emulator, "arguments").ToList();
         List<string> missing = (emulator.array("firmware") ?? []).objects()
            .Where(file => file.get("required") is true && !File.Exists(variable(file.text("env")!)))
            .Select(file => $"{file.text("env")}: {file.text("name")}" +
                            (file.text("note") is string note ? $" ({note})" : "")).ToList();
         found.Add(new FoundEmulator(new GameStarter(command, arguments), missing));
      }

      // One that can start now goes before one that still needs a file; the package's order stays otherwise.
      return found.OrderBy(one => one.missing_files.Count > 0).ToList();
   }

   /// <summary>An emulator's command, or null when this computer does not have it. The user's own variable counts
   /// first, then the copy the package carries, the search path, Flatpak and the usual places.</summary>
   private static IReadOnlyList<string>? command_of(JsonObject emulator, Dictionary<string, string> names)
   {
      string? program = emulator.text("env") is string named && variable(named) is string given && File.Exists(given)
         ? given
         : null;

      if (program is null && emulator.child("bundled")?.child(carried_key)?.text("program") is string carried &&
          File.Exists(carried))
      {
         return [carried];
      }

      program ??= words(emulator, "programs").Select(name => Programs.find(name)).OfType<string>().FirstOrDefault();

      if (program is null && emulator.text("flatpak") is string app && has_flatpak(app, names))
      {
         return [FLATPAK, "run", app];
      }

      program ??= of_system(emulator.child("places") ?? []).Select(place => existing(place, names)).OfType<string>()
                                                           .FirstOrDefault();

      return program is null ? null
         : emulator.get("windows_program") is not true || OperatingSystem.IsWindows() ? [program]
         : Programs.find(WINE) is string wine ? [wine, program]
         : null;
   }

   /// <summary>The key of this computer's copy of an emulator in a package, such as windows-x86_64.</summary>
   private static string carried_key => TargetPackages.system + "-" + RuntimeInformation.OSArchitecture switch
   {
      Architecture.X64 => "x86_64",
      Architecture.Arm64 => "arm64",
      Architecture other => other.ToString(),
   };

   private static bool has_flatpak(string app, Dictionary<string, string> names)
   {
      return Programs.find(FLATPAK) is not null &&
             flatpak_folders.Any(folder => Directory.Exists(Path.Combine(expanded(folder, names)!, app)));
   }

   private static string? variable(string name) => Environment.GetEnvironmentVariable(name) is { Length: > 0 } value
      ? value
      : null;

   [GeneratedRegex(@"\d+\.\d+")]
   private static partial Regex version_number();

   [GeneratedRegex(@"\{([a-z][a-z0-9_]*)\}")]
   private static partial Regex place_name();
}
