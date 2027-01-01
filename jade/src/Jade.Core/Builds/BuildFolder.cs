using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Projects;
using Jade.Core.Text;

namespace Jade.Core.Builds;

/// <summary>What a build folder says of the memory of the GBA programs linked in it.</summary>
/// <param name="checks">Whether a program that does not fit fails the build.</param>
/// <param name="reserve">The bytes kept for the stack.</param>
/// <param name="arena">The screens' memory of every game, or null for each game's own.</param>
/// <param name="is_gba">Whether it builds for the GBA.</param>
internal sealed record LinkSettings(bool checks, int reserve, int? arena, bool is_gba);

/// <summary>A folder CMake has configured for building.</summary>
/// <param name="path">The folder.</param>
internal sealed partial class BuildFolder(string path)
{
   /// <summary>The setting that turns the memory checks on.</summary>
   public const string CHECKS = "CAPSULE_GBA_MEMORY_CHECKS";

   /// <summary>The setting of the bytes kept for the stack.</summary>
   public const string RESERVE = "CAPSULE_GBA_STACK_RESERVE";

   /// <summary>The setting of the screens' memory.</summary>
   public const string ARENA = "CAPSULE_SCREEN_ARENA_BYTES";

   /// <summary>The largest reserve: all of the fast memory.</summary>
   public const int MAX_RESERVE = 32768;

   private const string CACHE = "CMakeCache.txt";

   /// <summary>A game's folder of build folders, one per target.</summary>
   private const string GAME_BUILDS = "build";

   private const string TOOLCHAIN = "CMAKE_TOOLCHAIN_FILE";
   private const string GBA_ONLY = "CAPSULE_GBAFIX";
   private const string SYMBOL_LISTER = "CMAKE_NM";
   private const string ON = "ON";
   private const string OFF = "OFF";
   private const int DEFAULT_RESERVE = 2048;
   private const int SEARCH_DEPTH = 3;
   private const int MACHINE_OFFSET = 18;
   private const int ARM = 40;

   private static readonly byte[] program_mark = [0x7F, (byte)'E', (byte)'L', (byte)'F'];
   private static readonly TimeSpan lister_limit = TimeSpan.FromSeconds(30);

   /// <summary>The settings that can be changed here, and the types CMake gives them.</summary>
   private static readonly OrderedDictionary<string, string> types = new()
   {
      [CHECKS] = "BOOL", [RESERVE] = "STRING", [ARENA] = "STRING",
   };

   public string path { get; } = path;

   private string cache_path
   {
      get
      {
         string file = Path.Combine(path, CACHE);
         return File.Exists(file)
            ? file
            : throw new DocumentError($"{path}: no {CACHE} (configure the build folder with CMake first)");
      }
   }

   /// <summary>The configured build folders of a game's folder, those for the GBA first.</summary>
   public static List<BuildFolder> of_game(string game_folder)
   {
      List<string> found = File.Exists(Path.Combine(game_folder, CACHE)) ? [game_folder] : [];
      found.AddRange(new[] { game_folder, Path.Combine(game_folder, GAME_BUILDS) }
                     .Where(Directory.Exists).SelectMany(folder => Directory.EnumerateDirectories(folder))
                     .Where(folder => File.Exists(Path.Combine(folder, CACHE))));
      return found.Select(folder => new BuildFolder(folder)).OrderBy(build => !build.settings().is_gba)
                  .ThenBy(build => Path.GetFileName(build.path), PythonText.order).ToList();
   }

   /// <summary>Reads the settings.</summary>
   /// <exception cref="DocumentError">CMake has not configured the folder.</exception>
   public LinkSettings settings()
   {
      Dictionary<string, string> cache = read_cache();
      string toolchain = cache.GetValueOrDefault(TOOLCHAIN, "").ToLowerInvariant();
      bool is_gba = cache.ContainsKey(GBA_ONLY) || PathText.unified(toolchain).Split('/')[^1].Contains("gba") ||
                    toolchain.Contains("devkitarm");
      return new LinkSettings(
         cache.GetValueOrDefault(CHECKS, ON).ToUpperInvariant() is "1" or ON or "YES" or "TRUE" or "Y",
                              number(cache.GetValueOrDefault(RESERVE)) ?? engine_reserve(),
                              number(cache.GetValueOrDefault(ARENA)), is_gba);
   }

   /// <summary>Changes a setting; the next build reads it.</summary>
   /// <param name="name">The setting's name.</param>
   /// <param name="value">Its new value; empty for the screens' memory: each game's own.</param>
   /// <exception cref="DocumentError">The value is not allowed, or CMake has not configured the folder.</exception>
   public void set(string name, string value)
   {
      check(name, value);
      List<string> lines = File.ReadAllText(cache_path).ReplaceLineEndings("\n").TrimEnd('\n').Split('\n').ToList();
      int position = lines.FindIndex(line => cache_line().Match(line) is { Success: true } found &&
                                             found.Groups["name"].Value == name);

      if (position < 0)
      {
         lines.Add($"{name}:{types[name]}={value}");
      }
      else
      {
         lines[position] = $"{name}:{cache_line().Match(lines[position]).Groups["type"].Value}={value}";
      }

      File.WriteAllText(cache_path, string.Join('\n', lines) + "\n", new UTF8Encoding(false));
   }

   /// <summary>Reads the memory each linked GBA program takes, the newest program first.</summary>
   /// <returns>The reports, and why programs could not be read.</returns>
   public (List<MemoryReport> reports, List<string> problems) memory_reports()
   {
      int reserve = settings().reserve;
      string? lister = symbol_lister();
      List<MemoryReport> reports = [];
      List<string> problems = [];

      foreach (string program in programs())
      {
         try
         {
            if (lister is null)
            {
               throw new DocumentError("no nm found (install devkitARM or binutils, or configure a GBA build folder)");
            }

            ProgramRun run = Programs.run([lister, program], lister_limit);

            if (run.exit_code != 0)
            {
               string reason = run.errors.Trim() is { Length: > 0 } said ? said : "failed";
               throw new DocumentError($"{lister} {Path.GetFileName(program)}: {reason}");
            }

            reports.Add(MemoryReport.of_symbols(run.output, Path.GetFileNameWithoutExtension(program), reserve));
         }
         catch (DocumentError e)
         {
            problems.Add(e.Message);
         }
      }

      return (reports, problems);
   }

   private static void check(string name, string value)
   {
      switch (name)
      {
         case CHECKS when value.ToUpperInvariant() is not (ON or OFF):
            throw new DocumentError($"{CHECKS} is ON or OFF");

         case RESERVE:
            int reserve = number(value) ??
                          throw new DocumentError($"{RESERVE}: a number of bytes, got {JsonText.repr(value)}");

            if (reserve is < 0 or > MAX_RESERVE)
            {
               throw new DocumentError($"{RESERVE}: 0-{MAX_RESERVE} bytes");
            }

            break;

         case ARENA when value.Length > 0:
            BuildSettings.all.First(setting => setting.key == BuildSettings.SCREEN_ARENA).parse(value);
            break;
      }
   }

   private Dictionary<string, string> read_cache()
   {
      Dictionary<string, string> found = [];

      foreach (string line in File.ReadLines(cache_path))
      {
         if (cache_line().Match(line) is { Success: true } setting)
         {
            found[setting.Groups["name"].Value] = setting.Groups["value"].Value;
         }
      }

      return found;
   }

   private string? symbol_lister()
   {
      string configured = read_cache().GetValueOrDefault(SYMBOL_LISTER, "");
      return File.Exists(configured) ? configured : Programs.find("arm-none-eabi-nm") ?? Programs.find("nm");
   }

   private IEnumerable<string> programs()
   {
      EnumerationOptions options = new() { RecurseSubdirectories = true, MaxRecursionDepth = SEARCH_DEPTH };
      return Directory.EnumerateFiles(path, "*.elf", options).Where(is_arm_program)
                      .OrderByDescending(File.GetLastWriteTimeUtc).ThenBy(file => file, PythonText.order);
   }

   private static bool is_arm_program(string file)
   {
      byte[] head = new byte[MACHINE_OFFSET + sizeof(ushort)];

      try
      {
         using FileStream stream = File.OpenRead(file);
         return stream.ReadAtLeast(head, head.Length, false) == head.Length && head.AsSpan().StartsWith(program_mark) &&
                BitConverter.ToUInt16(head, MACHINE_OFFSET) == ARM;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return false;
      }
   }

   /// <summary>The bytes the engine itself keeps for the stack.</summary>
   private static int engine_reserve()
   {
      string? file = EngineFolder.path is string engine ? Path.Combine(engine, "CMakeLists.txt") : null;
      return File.Exists(file) && reserve_line().Match(File.ReadAllText(file)) is { Success: true } found
         ? int.Parse(found.Groups["bytes"].Value, CultureInfo.InvariantCulture)
         : DEFAULT_RESERVE;
   }

   private static int? number(string? text) =>
      text is not null && PythonText.parse_integer(text) is { } value && value >= int.MinValue && value <= int.MaxValue
         ? (int)value
         : null;

   [GeneratedRegex(@"^(?<name>[A-Za-z_][A-Za-z0-9_.-]*):(?<type>[A-Z]+)=(?<value>.*)$")]
   private static partial Regex cache_line();

   [GeneratedRegex(@"set\(" + RESERVE + @"\s+(?<bytes>\d+)")]
   private static partial Regex reserve_line();
}
