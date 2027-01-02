import Foundation

/// The programs started for plugins: commands, and windows of the Python editor. Their output goes into one log.
final class PluginRuns
{
   let log = OutputLog()

   /// How the output of programs reaches the editor's thread.
   var deliver: ProgramRun.Deliver = { DispatchQueue.main.async(execute: $0) }

   /// Called when the log or what runs changed.
   var on_change: () -> Void = {}

   /// Called before a program starts, which reads the game from its files. Says whether to go on.
   var on_start: () -> Bool = { true }

   /// Called when a program ended: it may have changed the game's files.
   var on_end: () -> Void = {}

   /// When the game's files changed last, as far as this program knows: another time means a program changed them.
   var file_times: [String: Date] = [:]

   private var programs: [Int: (title: String, run: ProgramRun)] = [:]
   private var last = 0

   /// What runs, by numbers.
   var running: [(id: Int, title: String)] { programs.sorted { $0.key < $1.key }.map { ($0.key, $0.value.title) } }

   /// Starts a program.
   func start(_ step: BuildPlan.Step) throws
   {
      guard on_start() else
      {
         return
      }

      last += 1
      let id = last
      log.add("==== \(step.title)")
      let run = try ProgramRun(step, host: BuildHost.current, deliver: deliver, on_lines: { [weak self] in
         self?.log.add($0)
         self?.on_change()
      }, on_end: { [weak self] in self?.end(id, $0) })
      programs[id] = (step.title, run)
      on_change()
   }

   private func end(_ id: Int, _ end: ProgramRun.End)
   {
      let title = programs[id]?.title ?? ""
      programs[id] = nil

      switch end
      {
         case .exit(0):
            log.add("\(title): done")

         case .exit(let status):
            log.add("error: \(title): ended with status \(status)")

         case .crash:
            log.add("error: \(title): it crashed")
      }

      on_change()
      on_end()
   }

   func stop(_ id: Int)
   {
      if let (title, run) = programs.removeValue(forKey: id)
      {
         run.stop()
         log.add("\(title): stopped")
         on_change()
         on_end()
      }
   }
}

/// A tab of the Plugins page that starts programs, with their log below.
class PluginRunPanel: PluginPanel
{
   static let LOG = "plugin output"
   private static let LOG_HEIGHT = 180.0

   let runs: PluginRuns

   init(_ plugins: GamePlugins, _ runs: PluginRuns)
   {
      self.runs = runs
      super.init(plugins)
   }

   /// What the programs printed, and what runs.
   var log_view: Node
   {
      let running = runs.running
      let names = running.map { "\($0.title) (\($0.id))" }
      let entries = zip(running, names).map { program, name in
         MenuEntry(name) { [weak self] in self?.runs.stop(program.id) }
      }

      return .column(
         .row(.label(running.isEmpty ? "Nothing runs" : "Running: \(names.joined(separator: ", "))").with(fills: true),
              Node(.menu_button("Stop", entries)).with(enabled: !running.isEmpty),
              .button("Copy") { [weak self] in self.map { $0.host.copy($0.runs.log.lines.joined(separator: "\n")) } },
              .button("Clear")
              { [weak self] in
                 self?.runs.log.clear()
                 self?.refresh()
              }),
         Node(.log(runs.log)).with(key: PluginRunPanel.LOG, fills: true)).with(height: PluginRunPanel.LOG_HEIGHT)
   }
}
