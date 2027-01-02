/// Builds the open game and starts it: the controls above the pages, the Build menu, and the log of the builds.
///
/// Every page is saved first. What to build is remembered for each game, the emulators for all of them.
public final class BuildPanel: Panel
{
   /// The key of the log.
   static let LOG = "build log"

   private static let BUILD = "Build"
   private static let START = "Start"
   private static let STOP = "Stop"
   private static let ALL = "all"
   private static let ALL_TITLE = "All targets"
   private static let CHOOSE_EMULATOR = "Choose emulator"
   private static let CHOOSE_PROGRAM = "Choose program..."
   private static let LOOK = "Look for one"

   /// What is remembered: for a game and a name, and for a system's emulator.
   private static let CHOICES = "build/game/"
   private static let EMULATORS = "build/emulator/"

   /// The names of a game's choices.
   private static let TYPE_CHOICE = "build_type"
   private static let TARGET_CHOICE = "build"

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
      runner.on_not_started = { [weak self] in self?.host.tell(BuildType.test.title, $0) }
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

   /// The kind of build chosen.
   private var type: BuildType
   {
      return recall(BuildPanel.TYPE_CHOICE).flatMap(BuildType.init(rawValue:)) ?? .build
   }

   /// What this kind of build can be made for: the systems' ids, and all of them where it takes that.
   private var offered: [String] { BuildTarget.ALL.map(\.id) + (type.takes_all ? [BuildPanel.ALL] : []) }

   /// The target chosen last, or the first when this kind of build can't be made for it.
   private var target_choice: String
   {
      let offered = offered
      return recall(BuildPanel.TARGET_CHOICE).flatMap { offered.contains($0) ? $0 : nil } ?? offered[0]
   }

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

   /// Starts the chosen kind of build for the chosen target.
   public func build()
   {
      let choice = target_choice
      start(type, BuildTarget.ALL.filter { choice == BuildPanel.ALL || $0.id == choice })
   }

   /// Chooses Build and test, and starts it.
   public func build_and_test()
   {
      remember(BuildPanel.TYPE_CHOICE, BuildType.test.rawValue)
      build()
   }

   private func start(_ type: BuildType, _ targets: [BuildTarget])
   {
      let title = type.title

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
            chosen(try BuildPlan.make(project, for: $0, is_debug: type.is_debug, is_run: type.is_run, engine: engine,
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

   private var type_entries: [MenuEntry]
   {
      let chosen = type
      return BuildType.allCases.map { type in
         MenuEntry(type.title, ticked: type == chosen)
         { [weak self] in
            self?.remember(BuildPanel.TYPE_CHOICE, type.rawValue)
         }
      }
   }

   private var target_entries: [MenuEntry]
   {
      let chosen = target_choice
      return offered.map { id in
         MenuEntry(title(id), ticked: id == chosen) { [weak self] in self?.remember(BuildPanel.TARGET_CHOICE, id) }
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
         MenuEntry(BuildPanel.START, enabled: can_build, shortcut: "b") { [weak self] in self?.build() },
         MenuEntry(BuildType.test.title, enabled: can_build, shortcut: "F5") { [weak self] in self?.build_and_test() },
         MenuEntry(BuildPanel.STOP, enabled: is_running, shortcut: "shift+F5") { [weak self] in self?.stop() },
         MenuEntry(),
         MenuEntry("Build type", enabled: choices, entries: type_entries),
         MenuEntry("Target", enabled: choices, entries: target_entries),
         MenuEntry("Emulators", entries: emulator_entries),
         MenuEntry(),
         log_entry])
   }

   /// The controls above the pages.
   public var bar: Node
   {
      let list = { (list: List) in
         Node(.menu_button(self.title(of: list), self.entries(of: list))).with(tip: self.tip(of: list),
                                                                               enabled: self.can_choose)
      }
      let button = { (tool: Tool) in
         Node.button(tool.title) { [weak self] in self?.run(tool) }.with(tip: self.tip(of: tool),
                                                                          enabled: self.can_run(tool))
      }
      return .row(list(.type), list(.target), button(.start), button(.stop))
   }

   /// The lists of the build, for a window that shows them in its own way.
   public enum List: String, CaseIterable
   {
      case type = "build type", target = "build target"

      public var title: String { self == .type ? "Build Type" : "Target" }
   }

   /// Whether there is a game to choose for.
   public var can_choose: Bool { project() != nil }

   /// What is chosen in a list.
   public func title(of list: List) -> String { list == .type ? type.title : title(target_choice) }

   public func tip(of list: List) -> String { list == .type ? type.tip : "What the game is built for" }

   /// What a list offers; the entry chosen is ticked.
   public func entries(of list: List) -> [MenuEntry] { list == .type ? type_entries : target_entries }

   /// What the build's buttons do, for a window that shows them in its own way.
   public enum Tool: String, CaseIterable
   {
      case start, stop

      public var title: String { self == .start ? BuildPanel.START : BuildPanel.STOP }
   }

   public func can_run(_ tool: Tool) -> Bool { tool == .stop ? is_running : can_build }

   public func run(_ tool: Tool)
   {
      switch tool
      {
         case .start: build()
         case .stop: stop()
      }
   }

   public func tip(of tool: Tool) -> String
   {
      switch tool
      {
         case .start: return "\(type.tip) for \(title(target_choice)) (⌘B)"
         case .stop: return "Stop the build, or the game it started (⇧F5)"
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
