import Foundation

/// Runs the builds of a game one after another: each system's steps, then the game itself when it is to be started.
/// A system that fails does not stop the others.
final class GameBuild
{
   let log = OutputLog()

   /// What it does now, or how it went.
   private(set) var state = "Nothing has been built yet"

   /// Whether what runs is the built game, not a build.
   private(set) var is_game_running = false

   /// Called when the log, the state or what runs changed.
   var on_change: () -> Void = {}

   /// Called when all is done: whether everything was built, and the state.
   var on_finish: (Bool, String) -> Void = { _, _ in }

   /// Called when a game was built but not started.
   var on_not_started: (String) -> Void = { _ in }

   /// How the output of programs reaches the editor's thread.
   var deliver: ProgramRun.Deliver = { DispatchQueue.main.async(execute: $0) }

   private var host = BuildHost.current
   private var program: ProgramRun?
   private var plans: [BuildPlan] = []
   private var plan: BuildPlan?
   private var steps: [BuildPlan.Step] = []
   private var failed: [String] = []

   var is_running: Bool { program != nil }
   var is_building: Bool { is_running && !is_game_running }

   /// Runs some builds.
   /// - Returns: what is missing when none of them can run; nil: they run.
   func start(_ title: String, _ builds: [BuildPlan], host: BuildHost) -> [String]?
   {
      self.host = host
      let systems = builds.map(\.target.title).joined(separator: ", ")
      log.add("==== \(title): \(builds.first?.name ?? "") for \(systems)")

      if builds.allSatisfy({ !$0.problems.isEmpty })
      {
         builds.forEach(tell_missing)
         state = "Not built: something is missing"
         on_change()
         return builds.flatMap { build in build.problems.map { "\(build.target.title): \($0)" } }
      }

      (plans, failed) = (builds, [])
      next_plan()
      return nil
   }

   private func tell_missing(_ build: BuildPlan)
   {
      log.add(build.problems.map { "error: \(build.target.title): missing \($0)" })
   }

   private func next_plan()
   {
      while !plans.isEmpty
      {
         let next = plans.removeFirst()
         plan = next

         if next.problems.isEmpty
         {
            steps = next.steps
            return next_step()
         }

         tell_missing(next)
         failed.append(next.target.title)
      }

      plan = nil
      finish()
   }

   private func next_step()
   {
      if !steps.isEmpty
      {
         return launch(steps.removeFirst(), is_game: false)
      }

      if let plan
      {
         let output = plan.output
         log.add("built \(plan.name) for \(plan.target.title): \(output ?? plan.out)")

         if plan.run != nil || plan.run_problem != nil
         {
            return start_game(plan, output)
         }
      }

      next_plan()
   }

   private func start_game(_ plan: BuildPlan, _ output: String?)
   {
      let missing = output == nil ? "the build made no \(plan.target.file(of: plan.name)) to start" : nil

      if let problem = plan.run_problem ?? missing
      {
         log.add("error: \(problem)")
         failed.append(plan.target.title)
         on_not_started("Built, but not started: \(problem)." + (plan.target.run == .native ? "" :
            "\n\nThe Build menu has Choose \(plan.target.title) emulator..."))
         return next_plan()
      }

      // The file is where the build made it, which may be below its folder.
      let emulator = Array(plan.run?.command.dropLast() ?? [])
      launch(BuildPlan.start(plan.target, plan.out, plan.name, with: emulator), is_game: true)
   }

   private func launch(_ step: BuildPlan.Step, is_game: Bool)
   {
      log.add(["== \(step.title)", "$ \(step.shown)"])
      state = step.title + "..."
      is_game_running = is_game

      do
      {
         program = try ProgramRun(step, host: host, deliver: deliver, on_lines: { [weak self] in
            self?.log.add($0)
            self?.on_change()
         }, on_end: { [weak self] in self?.ended(step, $0) })
         on_change()
      }
      catch
      {
         is_game_running = false
         fail(step, words(for: error))
      }
   }

   private func ended(_ step: BuildPlan.Step, _ end: ProgramRun.End)
   {
      let was_game = is_game_running
      (program, is_game_running) = (nil, false)

      switch end
      {
         case .exit(let status) where was_game:
            log.add("the game ended (exit status \(status))")
            next_plan()

         case .crash where was_game:
            log.add("the game crashed")
            next_plan()

         case .exit(0):
            next_step()

         case .exit(let status):
            fail(step, "exit status \(status)")

         case .crash:
            fail(step, "crashed")
      }
   }

   private func fail(_ step: BuildPlan.Step, _ why: String)
   {
      log.add("error: \(step.title.lowercased()) failed (\(why))")
      failed += [plan?.target.title].compactMap { $0 }
      steps = []
      next_plan()
   }

   private func finish()
   {
      state = failed.isEmpty ? "Done" : "Failed: " + failed.joined(separator: ", ")
      log.add("==== \(state)")
      on_change()
      on_finish(failed.isEmpty, state)
   }

   /// Stops what runs: the build with all that would follow, or the game.
   func stop()
   {
      guard let program else
      {
         return
      }

      let was_game = is_game_running
      program.stop()
      (self.program, is_game_running, plans, steps) = (nil, false, [], [])
      log.add(was_game ? "stopped the game" : "stopped the build")

      if !was_game
      {
         failed.append(plan?.target.title ?? "Build")
      }

      plan = nil
      finish()
   }
}
