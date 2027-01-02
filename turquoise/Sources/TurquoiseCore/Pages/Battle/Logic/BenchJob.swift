import Foundation

/// Builds the bench and runs a scenario on it; tests put their own in its place.
protocol BenchRunning: AnyObject, Sendable
{
   /// Runs a scenario; called away from the window's thread, which it holds up until the run has ended.
   func build_and_run(_ project: BattleProject, _ scenario: JsonObject, generator: String?, traces: [String],
                      progress: BenchRunner.Progress?) throws -> BenchRun

   /// Ends the run from any other thread; it then throws `BenchCancelled`.
   func stop()
}

extension BenchRunner: BenchRunning
{
}

/// One build and run of the bench beside the window.
final class BenchJob: @unchecked Sendable
{
   private let runner: BenchRunning
   private let threads: GamePlugins.Threads
   private let lock = NSLock()

   /// The newest progress the window hasn't shown yet. A build writes more lines than can be shown one by one.
   private var news: String?

   init(_ runner: BenchRunning, _ threads: GamePlugins.Threads)
   {
      self.runner = runner
      self.threads = threads
   }

   /// Starts the work. Both functions are called on the window's thread.
   func start(_ project: BattleProject, _ scenario: JsonObject, generator: String, traces: [String],
              on_progress: @escaping (String) -> Void, on_end: @escaping (Result<BenchRun, Error>) -> Void)
   {
      threads.away { [self] in
         let result = Result {
            try runner.build_and_run(project, scenario, generator: generator, traces: traces) { [self] phase, text in
               if put("\(phase.rawValue): \(text)")
               {
                  threads.back { [self] in take().map(on_progress) }
               }
            }
         }
         threads.back { on_end(result) }
      }
   }

   func stop() { runner.stop() }

   /// Keeps the newest progress; says whether the window has to be told.
   private func put(_ text: String) -> Bool
   {
      return lock.withLock {
         defer { news = text }
         return news == nil
      }
   }

   private func take() -> String?
   {
      return lock.withLock {
         defer { news = nil }
         return news
      }
   }
}
