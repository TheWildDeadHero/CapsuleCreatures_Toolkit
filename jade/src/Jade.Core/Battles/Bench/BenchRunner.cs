using System.Collections.Concurrent;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Battles.Bench;

/// <summary>What a run of the bench needs. It holds no open document, so another thread can use it.</summary>
/// <param name="battle">The battle's file.</param>
/// <param name="cache">The folder the bench is built in.</param>
/// <param name="cache_name">What messages call it.</param>
/// <param name="generator">The random generator.</param>
/// <param name="source">Its source file, or null for the engine's own.</param>
/// <param name="scenario">A copy of the scenario.</param>
/// <param name="traces">What to record besides the transcript.</param>
internal sealed record BenchJob(string battle, string cache, string cache_name, string generator, string? source,
                                JsonObject scenario, IReadOnlyList<string> traces)
{
   private const string BUILD_FOLDER = "build";

   /// <summary>A run of a scenario with the battle as its files are saved.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="scenario">The scenario.</param>
   /// <param name="generator">The random generator.</param>
   /// <param name="traces">What to record besides the transcript.</param>
   /// <exception cref="DocumentError">The scenario is wrong, or the generator is unknown.</exception>
   public static BenchJob of(BattleProject project, JsonObject scenario, string generator, IReadOnlyList<string> traces)
   {
      List<string> problems = ScenarioCheck.problems(scenario);

      if (problems.Count > 0)
      {
         throw new DocumentError(string.Join("; ", problems));
      }

      string cache = Path.Combine(ScenarioFiles.game_folder(project), BUILD_FOLDER, ScenarioFiles.FOLDER, generator);
      return new BenchJob(Path.GetFullPath(project.battle.path), cache, ScenarioFiles.relative(project, cache),
                          generator,
                          Generators.source_of(generator), JsonValues.copy_object(scenario), traces);
   }
}

/// <summary>Builds the engine's bench for a game and runs scenarios with it.</summary>
internal sealed class BenchRunner : IDisposable
{
   private const string TARGET = "capsule_bench_game";
   private const string CACHE_FILE = "CMakeCache.txt";
   private const int LONGEST_LOG = 4000;

   private static readonly TimeSpan patience = TimeSpan.FromSeconds(120);

   private readonly BenchProgram program = new();
   private readonly ConcurrentQueue<string> messages = new();

   /// <summary>The newest message since the last call, or null.</summary>
   public string? news()
   {
      string? last = null;

      while (messages.TryDequeue(out string? message))
      {
         last = message;
      }

      return last;
   }

   /// <summary>Stops the build or the run; another thread may call it.</summary>
   public void cancel() => program.cancel();

   /// <inheritdoc/>
   public void Dispose() => program.cancel();

   /// <summary>Builds the bench and runs the scenario.</summary>
   /// <exception cref="CancelledError">It was stopped.</exception>
   /// <exception cref="DocumentError">The build or the run failed.</exception>
   public BenchRun run(BenchJob job)
   {
      List<string> missing = Toolchain.missing();

      if (missing.Count > 0)
      {
         throw new DocumentError(Toolchain.advice(missing));
      }

      string bench = build(job);
      messages.Enqueue("run: running the scenario");
      string[] traces = job.traces.Count > 0 ? ["--trace", string.Join(",", job.traces)] : [];
      (int status, string output, string errors) =
         program.run([bench, "-", .. traces], JsonText.format_flat(job.scenario), patience);
      return new BenchRun(status, output, errors, job.generator);
   }

   private string build(BenchJob job)
   {
      bool is_first = !File.Exists(Path.Combine(job.cache, CACHE_FILE));
      messages.Enqueue(is_first
         ? $"configure: configuring the bench in {job.cache_name} (the first build of this folder compiles the " +
           "engine's battle modules: a minute or two)"
         : "build: rebuilding the bench (only what changed since the last build)");
      (string key, string value)[] settings =
      [
         ("CAPSULE_BENCH_MANIFEST", job.battle), ("CAPSULE_BENCH_RNG", job.generator),
         ("CAPSULE_BENCH_RNG_SOURCE", job.source ?? ""),
      ];
      Dictionary<string, string> cached = read_cache(job.cache);

      if (settings.Any(one => cached.GetValueOrDefault(one.key, "") != one.value))
      {
         step([Toolchain.CMAKE, "-S", EngineFolder.required, "-B", job.cache, "-DCAPSULE_PLATFORM=headless",
               "-DCMAKE_BUILD_TYPE=Release", .. settings.Select(one => $"-D{one.key}={one.value}")],
              "configuring the bench");
      }

      step([Toolchain.CMAKE, "--build", job.cache, "--target", TARGET, "-j", $"{Environment.ProcessorCount}"],
           "building the bench");
      string made = Path.Combine(job.cache, TARGET + (OperatingSystem.IsWindows() ? ".exe" : ""));
      return File.Exists(made) ? made : throw new DocumentError($"{made}: the build made no bench");
   }

   private void step(IReadOnlyList<string> command, string what)
   {
      (int status, string output, string errors) = program.run(command, null, null,
                                                               line => messages.Enqueue($"log: {line}"));

      if (status != 0)
      {
         string log = output + errors;
         throw new DocumentError($"{what} failed:\n{log[Math.Max(0, log.Length - LONGEST_LOG)..]}");
      }
   }

   private static Dictionary<string, string> read_cache(string folder)
   {
      string path = Path.Combine(folder, CACHE_FILE);
      Dictionary<string, string> found = [];

      foreach (string line in File.Exists(path) ? File.ReadAllLines(path) : [])
      {
         int equal = line.IndexOf('=');
         int colon = line.IndexOf(':');

         if (colon > 0 && equal > colon)
         {
            found[line[..colon]] = line[(equal + 1)..];
         }
      }

      return found;
   }
}
