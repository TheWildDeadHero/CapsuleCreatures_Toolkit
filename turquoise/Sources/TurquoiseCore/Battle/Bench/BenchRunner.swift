import Foundation

/// Builds the bench, a program made of the engine and the game's battle data as saved, and runs scenarios on it. The
/// work takes a while: do it on a thread of its own; `stop` ends it from any other.
public final class BenchRunner: @unchecked Sendable
{
   /// What the runner does now.
   public enum Phase: String
   {
      case configure
      case build

      /// A line the build wrote.
      case log
      case run
      case done
   }

   /// Told on the thread the work is on.
   public typealias Progress = (Phase, String) -> Void

   /// What a build needs and this computer lacks.
   public struct ToolchainMissing: MessageError
   {
      public let missing: [String]
      public var message: String { BenchToolchain.text(missing) }
   }

   private static let CACHE_FOLDER = "build/bench"
   private static let CMAKE_CACHE = "CMakeCache.txt"
   private static let TARGET = "capsule_bench_game"
   private static let MANIFEST_SETTING = "CAPSULE_BENCH_MANIFEST"
   private static let RNG_SETTING = "CAPSULE_BENCH_RNG"
   private static let SOURCE_SETTING = "CAPSULE_BENCH_RNG_SOURCE"

   /// How much of a failed build's output its message has, and how long a scenario may run.
   private static let LOG_TAIL = 4000
   private static let RUN_SECONDS = 120.0

   private let process = BenchProcess()

   public init() {}

   /// Stops the build or the run; the work then throws `BenchCancelled`.
   public func stop() { process.stop() }

   public var is_stopped: Bool { process.is_stopped }

   /// Lets the next work run after a stop.
   public func reset() { process.reset() }

   /// The folder the bench is built in with a generator.
   public static func cache_folder(_ project: BattleProject, _ generator: String) -> String
   {
      return Files.join(BenchScenario.game_folder(project), "\(CACHE_FOLDER)/\(generator)")
   }

   // -- building -----------------------------------------------------------------------------------------------------

   /// The settings a folder was configured with.
   private static func settings(_ folder: String) -> [String: String]
   {
      let text = (try? Files.read(Files.join(folder, CMAKE_CACHE))).map { String(decoding: $0, as: UTF8.self) } ?? ""
      let pairs = BenchText.lines(text).compactMap { line -> (String, String)? in
         guard let sign = line.firstIndex(of: "=") else
         {
            return nil
         }

         let name = line[..<sign].split(separator: ":", omittingEmptySubsequences: false)[0]
         return (String(name), String(line[line.index(after: sign)...]))
      }

      return Dictionary(pairs) { first, _ in first }
   }

   private func step(_ command: [String], _ what: String, _ progress: Progress?) throws
   {
      let outcome = try process.run(command) { progress?(.log, $0) }

      guard outcome.status == 0 else
      {
         throw DocumentError("\(what) failed:\n\(outcome.output.suffix(BenchRunner.LOG_TAIL))")
      }
   }

   /// Builds the bench for the battle data as saved: the first time all of it, later only what changed. Returns the
   /// program.
   public func build(_ project: BattleProject, generator: String = BenchLanguage.DEFAULT_RNG,
                     progress: Progress? = nil) throws -> String
   {
      let source = try BenchGenerators.source(project, generator)
      let missing = BenchToolchain.missing()

      guard missing.isEmpty, let cmake = BenchToolchain.find(BenchToolchain.CMAKE) else
      {
         throw ToolchainMissing(missing: missing)
      }

      let folder = BenchRunner.cache_folder(project, generator)
      let engine = try EngineFolder.find(for: project.battle.path)
      let known = BenchRunner.settings(folder)

      if Files.exists(Files.join(folder, BenchRunner.CMAKE_CACHE))
      {
         progress?(.build, "rebuilding the bench (only what changed since the last build)")
      }
      else
      {
         progress?(.configure, "configuring the bench in \(BenchScenario.relative_name(project, folder)) (the first " +
                               "build of this folder compiles the engine's battle modules: a minute or two)")
      }

      let wanted = [(BenchRunner.MANIFEST_SETTING, project.battle.path), (BenchRunner.RNG_SETTING, generator),
                    (BenchRunner.SOURCE_SETTING, source ?? "")]

      if wanted.contains(where: { (known[$0] ?? "") != $1 })
      {
         try step([cmake, "-S", engine, "-B", folder, "-DCAPSULE_PLATFORM=headless", "-DCMAKE_BUILD_TYPE=Release"] +
                  wanted.map { "-D\($0)=\($1)" }, "configuring the bench", progress)
      }

      try step([cmake, "--build", folder, "--target", BenchRunner.TARGET, "-j",
                "\(ProcessInfo.processInfo.activeProcessorCount)"], "building the bench", progress)
      let program = Files.join(folder, BenchRunner.TARGET)

      guard Files.exists(program) else
      {
         throw DocumentError("\(program): the build made no bench")
      }

      return program
   }

   // -- running ------------------------------------------------------------------------------------------------------

   private static func check(_ scenario: JsonObject) throws
   {
      let problems = BenchShape.problems(.object(scenario))

      guard problems.isEmpty else
      {
         throw DocumentError(problems.joined(separator: "; "))
      }
   }

   /// Runs a scenario on a built bench.
   /// - Parameter traces: what it writes besides the transcript.
   public func run(_ program: String, _ scenario: JsonObject, traces: [String] = [],
                   generator: String = BenchLanguage.DEFAULT_RNG, progress: Progress? = nil) throws -> BenchRun
   {
      if let unknown = traces.first(where: { !BenchLanguage.TRACES.contains($0) })
      {
         throw DocumentError("unknown trace \(JsonText.repr(unknown)) (\(BattleChecks.listed(BenchLanguage.TRACES)))")
      }

      try BenchRunner.check(scenario)
      progress?(.run, "running the scenario")
      let command = [program, "-"] + (traces.isEmpty ? [] : ["--trace", traces.joined(separator: ",")])
      let outcome = try process.run(command, input: JsonText.format_flat(.object(scenario)),
                                    seconds: BenchRunner.RUN_SECONDS)
      let run = try BenchRun(outcome.output, status: outcome.status, errors: outcome.errors, generator: generator)
      progress?(.done, run.is_ok ? "done" : "the bench reported errors")
      return run
   }

   /// Builds the bench and runs a scenario on it, with the scenario's own generator unless another is given.
   public func build_and_run(_ project: BattleProject, _ scenario: JsonObject, generator: String? = nil,
                             traces: [String] = [], progress: Progress? = nil) throws -> BenchRun
   {
      try BenchRunner.check(scenario)   // before a build that may take a while
      let generator = generator ?? BenchScenario.generator(scenario)
      let program = try build(project, generator: generator, progress: progress)
      return try run(program, scenario, traces: traces, generator: generator, progress: progress)
   }

   /// Runs a saved scenario and compares its transcript with the expected one. Returns what differs.
   public func check(_ project: BattleProject, _ path: String, progress: Progress? = nil) throws -> [String]
   {
      let scenario = try JsonText.load(path)
      try BenchRunner.check(scenario)

      guard let name = scenario.text("expect") else
      {
         throw DocumentError("\(path): no \"expect\" transcript")
      }

      let expected = Files.join(Files.folder(of: path), name)

      guard Files.exists(expected) else
      {
         throw DocumentError("\(path): the expected transcript \(name) is not there")
      }

      let text = String(decoding: try Files.read(expected), as: UTF8.self)
      let run = try build_and_run(project, scenario, progress: progress)
      return run.differences(text, scenario: path, Files.name(of: expected))
   }
}
