using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Pages;

namespace Jade.Core.Builds;

/// <summary>A program run for a build.</summary>
/// <param name="title">What it does.</param>
/// <param name="command">The program and its arguments.</param>
/// <param name="folder">The folder it runs in.</param>
/// <param name="environment">What it needs in its environment, besides this program's own.</param>
internal sealed record BuildStep(string title, IReadOnlyList<string> command, string folder,
                                 IReadOnlyDictionary<string, string> environment);

/// <summary>How a game is built for one target.</summary>
/// <param name="target">The target.</param>
/// <param name="name">The game's name in the build.</param>
/// <param name="folder">The build folder.</param>
/// <param name="steps">What is run, in order.</param>
/// <param name="problems">What is missing on this computer.</param>
internal sealed record BuildPlan(BuildTarget target, string name, string folder, IReadOnlyList<BuildStep> steps,
                                 IReadOnlyList<string> problems)
{
   /// <summary>The start of the names of the programs the engine builds.</summary>
   public const string PROGRAM_PREFIX = "capsule_";

   private const string BUILD_FOLDER = "build";
   private const string ADVICE = "run the umbrella's ./setup (setup.cmd on Windows) to install it";

   /// <summary>Plans a build.</summary>
   /// <param name="project">The game.</param>
   /// <param name="target">What it is built for.</param>
   /// <param name="is_debug">Whether it gets what debugging needs.</param>
   /// <exception cref="DocumentError">The project has no name.</exception>
   public static BuildPlan of(Document project, BuildTarget target, bool is_debug)
   {
      string game = ProjectManifest.game_folder(project);
      string name = project.data.text("name") is { Length: > 0 } given
         ? given
         : throw new DocumentError($"{project.path} has no name");
      string preset = target.preset_of(is_debug);
      string folder = Path.Combine(game, BUILD_FOLDER, preset);
      List<string> problems = BuildTools.missing(target).Select(problem => $"{problem}; {ADVICE}").ToList();

      if (EngineFolder.path is not string engine)
      {
         return new BuildPlan(target, name, folder, [], [.. problems, "the CapsuleCreatures engine; set " +
                                                                      $"{EngineFolder.VARIABLE} to its folder"]);
      }

      List<string> configure =
         ["cmake", "--preset", preset, "-B", folder, $"-DCAPSULE_GAMES={game}", "-DCAPSULE_ENGINE_TESTS=OFF"];

      // The engine's own build may have the sources of SDL2 already.
      string sdl = Path.Combine(engine, BUILD_FOLDER, preset, "_deps", "sdl2-src");

      if (File.Exists(Path.Combine(sdl, "CMakeLists.txt")))
      {
         configure.Add($"-DFETCHCONTENT_SOURCE_DIR_SDL2={sdl}");
      }

      if (target.run_kind == RunKind.Gba && BuildTools.unusual_devkitpro is string kit)
      {
         configure.Add($"-DDEVKITPRO={kit}");
      }

      Dictionary<string, string> environment = BuildTools.environment(target);
      return new BuildPlan(target, name, folder,
      [
         new BuildStep($"Configuring {name} ({preset})", configure, engine, environment),
         new BuildStep($"Building {name} ({preset})", ["cmake", "--build", folder], engine, environment),
      ], problems);
   }

   /// <summary>The built program, or null when there is none.</summary>
   public string? output()
   {
      foreach (string file in target.endings.Select(ending => PROGRAM_PREFIX + name + ending))
      {
         if (File.Exists(Path.Combine(folder, file)))
         {
            return Path.Combine(folder, file);
         }

         string? deeper = !Directory.Exists(folder) ? null
            : Directory.EnumerateFiles(folder, file, SearchOption.AllDirectories).Order(StringComparer.Ordinal)
                       .FirstOrDefault();

         if (deeper is not null)
         {
            return deeper;
         }
      }

      return null;
   }

   /// <summary>The step that starts the built program.</summary>
   /// <param name="starter">The command it is given to; empty: it starts itself.</param>
   public BuildStep start(IReadOnlyList<string> starter)
   {
      string program = output() ?? Path.Combine(folder, PROGRAM_PREFIX + name + target.endings[0]);
      string title = starter.Count == 0 ? "Starting the game"
         : $"Starting {Path.GetFileName(program)} in {Path.GetFileName(starter[^1])}";
      return new BuildStep(title, [.. starter, program], Path.GetDirectoryName(program)!,
                           new Dictionary<string, string>());
   }
}
