/// Builds the open game and starts it: the buttons above the pages, the Build menu, and the log of the builds.
///
/// Every page is saved first. What to build is remembered for each game, the emulators for all of them.
public final class BuildPanel: Panel
{
   /// The key of the log.
   static let LOG = "build log"

   private static let BUILD = "Build"
   private static let BUILD_AND_DEBUG = "Build and Debug"
   private static let ALL = "all"
   private static let ALL_TITLE = "All systems"
   private static let CHOOSE_EMULATOR = "Choose emulator"
   private static let CHOOSE_PROGRAM = "Choose program..."
   private static let LOOK = "Look for one"

   /// What is remembered: for a game and a name, and for a system's emulator.
   private static let CHOICES = "build/game/"
   private static let EMULATORS = "build/emulator/"
   private static let ON = "1"
   private static let OFF = "0"

   private let settings: UserSettings

   /// The open game's manifest, the engine it is built with, and how its pages are saved.
   private let project: () -> String?
   private let engine: (String) throws -> String
   private let save: () -> Bool
   private let runner = GameBuild()

   /// The computer the builds run on.
   var computer: () -> BuildHost = { BuildHost.current }

   /// Whether the log is shown below the page.
   public private(set) var is_log_shown = false

   init(settings: UserSettings, project: @escaping () -> String?, engine: @escaping (String) throws -> String,
        save: @escaping () -> Bool)
   {
      self.settings = settings
      self.project = project
      self.engine = engine
      self.save = save
      super.init()

      runner.on_change = { [weak self] in self?.refresh() }
      runner.on_not_started = { [weak self] in self?.host.tell(BuildPanel.BUILD_AND_DEBUG, $0) }
      runner.on_finish = { [weak self] is_built, state in
         self?.is_log_shown = self?.is_log_shown == true || !is_built
         self?.say("Build: " + (is_built ? state.lowercased() : state))
         self?.refresh()
      }
   }

   /// How the output of the programs reaches the editor's thread.
   func set_delivery(_ deliver: @escaping ProgramRun.Deliver) { runner.deliver = deliver }

   var state: String { runner.state }

   /// Whether a build runs; a game that was started does not count.
   public var is_building: Bool { runner.is_building }

   /// Whether a build or a started game runs.
   public var is_running: Bool { runner.is_running }

   // -- choices ------------------------------------------------------------------------------------------------------

   private func recall(_ name: String) -> String?
   {
      return project().flatMap { settings["\(BuildPanel.CHOICES)\($0)/\(name)"] }
   }

   private func remember(_ name: String, _ value: String)
   {
      if let project = project()
      {
         settings["\(BuildPanel.CHOICES)\(project)/\(name)"] = value
         refresh()
      }
   }

   private static func known(_ id: String?) -> String?
   {
      return id.flatMap { id in BuildTarget.ALL.contains { $0.id == id } ? id : nil }
   }

   /// What Build builds: a system's id, or all of them.
   private var build_choice: String
   {
      let choice = recall("build")
      return choice == BuildPanel.ALL ? BuildPanel.ALL : BuildPanel.known(choice) ?? BuildTarget.ALL[0].id
   }

   private var debug_choice: String { BuildPanel.known(recall("debug")) ?? BuildTarget.ALL[0].id }

   private var is_debug: Bool { recall("build_debug") == BuildPanel.ON }

   private func title(_ choice: String) -> String
   {
      return BuildTarget.ALL.first { $0.id == choice }?.title ?? BuildPanel.ALL_TITLE
   }

   private func choose_emulator(_ target: BuildTarget)
   {
      let key = BuildPanel.EMULATORS + target.run.rawValue
      let chosen = settings[key]
      let answers = [BuildPanel.CHOOSE_PROGRAM, BuildPanel.LOOK]
      let question = "Emulator in use: \(chosen ?? "the first one found on this computer")"

      switch host.ask_which(BuildPanel.CHOOSE_EMULATOR, question, answers).map({ answers[$0] })
      {
         case BuildPanel.CHOOSE_PROGRAM:
            let folder = chosen.map(Files.folder)
            host.open_file(FileQuestion(BuildPanel.CHOOSE_EMULATOR, [], folder: folder)).map { settings[key] = $0 }

         case BuildPanel.LOOK:
            settings[key] = nil

         default:
            break
      }
   }

   // -- building -----------------------------------------------------------------------------------------------------

   /// Builds the game for the systems chosen for Build.
   public func build()
   {
      let targets = BuildTarget.ALL.filter { build_choice == BuildPanel.ALL || $0.id == build_choice }
      start(BuildPanel.BUILD, targets, is_debug: is_debug, is_run: false)
   }

   /// Builds the game to find errors in it, then starts it.
   public func build_and_debug()
   {
      let targets = BuildTarget.ALL.filter { $0.id == debug_choice }
      start(BuildPanel.BUILD_AND_DEBUG, targets, is_debug: true, is_run: true)
   }

   private func start(_ title: String, _ targets: [BuildTarget], is_debug: Bool, is_run: Bool)
   {
      guard let project = project() else
      {
         return host.tell(title, "Open a game first.")
      }

      guard !is_building else
      {
         return
      }

      // A game that still runs is replaced by the new build.
      runner.stop()

      guard save() else
      {
         return host.tell(title, "A page could not be saved, so nothing was built.")
      }

      attempt(title)
      {
         let computer = self.computer()
         let engine = try self.engine(project)
         let plans = try targets.map
         {
            chosen(try BuildPlan.make(project, for: $0, is_debug: is_debug, is_run: is_run, engine: engine,
                                      host: computer))
         }
         is_log_shown = true

         if let missing = runner.start(title, plans, host: computer)
         {
            throw DocumentError("This computer is missing what the build needs:\n\n" + missing.joined(separator: "\n"))
         }
      }
   }

   /// A plan with the emulator the user chose in place of the one found.
   private func chosen(_ plan: BuildPlan) -> BuildPlan
   {
      guard plan.run != nil || plan.run_problem != nil, plan.target.run != .native,
            let program = settings[BuildPanel.EMULATORS + plan.target.run.rawValue] else
      {
         return plan
      }

      var changed = plan
      changed.run = BuildPlan.start(plan.target, plan.out, plan.name, with: Emulators.command(of: program))
      changed.run_problem = nil
      return changed
   }

   /// Stops the build, or the game it started.
   public func stop() { runner.stop() }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private var build_entries: [MenuEntry]
   {
      let systems = BuildTarget.ALL.map { ($0.id, $0.title) } + [(BuildPanel.ALL, BuildPanel.ALL_TITLE)]
      let choice = build_choice
      let is_debug = is_debug
      return systems.map { id, title in
         MenuEntry(title, ticked: id == choice) { [weak self] in self?.remember("build", id) }
      } + [MenuEntry(), MenuEntry("Debug preset", ticked: is_debug)
      { [weak self] in
         self?.remember("build_debug", is_debug ? BuildPanel.OFF : BuildPanel.ON)
      }]
   }

   private var debug_entries: [MenuEntry]
   {
      let choice = debug_choice
      return BuildTarget.ALL.map { target in
         MenuEntry(target.title, ticked: target.id == choice) { [weak self] in self?.remember("debug", target.id) }
      }
   }

   private var emulator_entries: [MenuEntry]
   {
      return BuildTarget.ALL.filter { $0.run != .native }.map { target in
         MenuEntry("Choose \(target.title) emulator...") { [weak self] in self?.choose_emulator(target) }
      }
   }

   /// Shows the log, or hides it.
   public func toggle_log()
   {
      is_log_shown.toggle()
      refresh()
   }

   private var log_entry: MenuEntry
   {
      return MenuEntry("Show build log", ticked: is_log_shown) { [weak self] in self?.toggle_log() }
   }

   private var can_build: Bool { project() != nil && !is_building }

   /// The Build menu.
   public var menu: PageMenu
   {
      let choices = project() != nil
      return PageMenu(BuildPanel.BUILD, [
         MenuEntry(BuildPanel.BUILD, enabled: can_build, shortcut: "b") { [weak self] in self?.build() },
         MenuEntry("Build for", enabled: choices, entries: build_entries),
         MenuEntry(),
         MenuEntry(BuildPanel.BUILD_AND_DEBUG, enabled: can_build, shortcut: "F5")
         { [weak self] in
            self?.build_and_debug()
         },
         MenuEntry("Build and Debug for", enabled: choices, entries: debug_entries),
         MenuEntry("Stop", enabled: is_running, shortcut: "shift+F5") { [weak self] in self?.stop() },
         MenuEntry()] + emulator_entries + [MenuEntry(), log_entry])
   }

   /// The buttons above the pages.
   public var bar: Node
   {
      let choices = project() != nil
      let button = { (tool: Tool) in
         Node.button(tool.title) { [weak self] in self?.run(tool) }.with(tip: self.tip(of: tool),
                                                                          enabled: self.can_run(tool))
      }
      return .row(
         button(.build),
         Node(.menu_button(title(build_choice), entries(of: .build))).with(tip: "What Build builds", enabled: choices),
         button(.debug),
         Node(.menu_button(title(debug_choice), entries(of: .debug)))
            .with(tip: "What Build and Debug builds and starts", enabled: choices),
         button(.stop))
   }

   /// What the build's buttons do, for a window that shows them in its own way.
   public enum Tool: String, CaseIterable
   {
      case build, debug, stop

      public var title: String
      {
         switch self
         {
            case .build: return BuildPanel.BUILD
            case .debug: return BuildPanel.BUILD_AND_DEBUG
            case .stop: return "Stop"
         }
      }
   }

   public func can_run(_ tool: Tool) -> Bool { tool == .stop ? is_running : can_build }

   public func run(_ tool: Tool)
   {
      switch tool
      {
         case .build: build()
         case .debug: build_and_debug()
         case .stop: stop()
      }
   }

   public func tip(of tool: Tool) -> String
   {
      switch tool
      {
         case .build:
            return "Build the game for \(title(build_choice)) (\(is_debug ? "debug" : "release") preset; ⌘B)"

         case .debug:
            return "Build the debug preset for \(title(debug_choice)) and start it (F5)"

         case .stop:
            return "Stop the build, or the game it started (⇧F5)"
      }
   }

   /// What a button builds, to choose from; empty: there is nothing to choose.
   public func entries(of tool: Tool) -> [MenuEntry]
   {
      switch tool
      {
         case .build: return build_entries
         case .debug: return debug_entries + [MenuEntry()] + emulator_entries
         case .stop: return []
      }
   }

   /// The log with its buttons.
   public override func view() -> Node
   {
      return .column(
         .row(.label(state).with(fills: true),
              .button("Stop") { [weak self] in self?.stop() }.with(enabled: is_running),
              .button("Copy")
              { [weak self] in
                 self.map { $0.host.copy($0.runner.log.lines.joined(separator: "\n")) }
              },
              .button("Clear")
              { [weak self] in
                 self?.runner.log.clear()
                 self?.refresh()
              },
              .button("Hide")
              { [weak self] in
                 self?.is_log_shown = false
                 self?.refresh()
              }),
         Node(.log(runner.log)).with(key: BuildPanel.LOG, fills: true))
   }
}
