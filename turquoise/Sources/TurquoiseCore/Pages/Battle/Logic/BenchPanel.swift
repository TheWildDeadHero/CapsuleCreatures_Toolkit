/// The Bench page: test battles kept as scenarios in the game's bench folder, and the runs of them on the engine.
///
/// On the left are the scenarios, in the middle the picked one's form, on the right its runs. A run builds the bench
/// with the battle data as saved, beside the window; its transcript can be kept as the expected one and later runs
/// are compared with it.
final class BenchPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let SCENARIOS = "scenarios"
      static let CHOICES = "choices"
      static let ANSWERS = "answers"
      static let PROBLEM = "form problem"
      static let GENERATOR = "Generator"
      static let PROGRESS = "progress"
      static let TOOLCHAIN = "toolchain"
      static let FILTER = "Filter"
      static let EVENTS = "events"
      static let OUTCOME = "outcome"
   }

   /// What the bench folder and the places beside it hold, as last read.
   private struct Folder
   {
      let paths: [String]
      let outdated: [String]
      let generators: [String]
      let generator_problem: String?
      let revisions: [Int]
   }

   private static let SCENARIOS_WIDTH = 190.0
   private static let FORM_WIDTH = 520.0

   /// Files saved together run a scenario once.
   private static let SAVE_PAUSE = 0.25

   /// Makes what builds and runs, and looks for what it needs; tests replace them.
   var make_runner: () -> BenchRunning = { BenchRunner() }
   var find_missing: @Sendable () -> [String] = { BenchToolchain.missing() }
   var threads = GamePlugins.Threads.beside

   private var folder: Folder?

   /// The picked scenario's file.
   private(set) var selected: String?

   /// The form while it can't be read back, or while a text is being typed.
   var draft: (form: BenchForm, problem: String?)?
   let typed = TypedText()

   /// The party whose members are shown, and the rows picked in the tables.
   var party = 0
   var rows: [BenchForm.Table: Int] = [:]

   var generator = BenchLanguage.DEFAULT_RNG
   var job: BenchJob?

   /// What the build needs and this computer lacks; nil while nobody has looked.
   var missing: [String]?
   var progress = "Not run yet."
   var last_run: BenchRun?

   /// The file of the scenario the last run was of.
   var run_path: String?

   /// How the last run compares with the expected transcript.
   var outcome: (text: String, style: TextStyle)?
   var runs_on_save = false

   var filters = Filter.STARTING
   var words = ""

   /// The rows of the event list, made once for each run and filter.
   var events: EventRows?

   private var watched: Set<ObjectIdentifier> = []
   private var waiting: WaitingWork?

   deinit
   {
      job?.stop()
   }

   override var id: String { "bench" }
   override var title: String { "Bench" }
   override var group: BattleGroup { .logic }
   override var own_document: Document { document_of_scenario ?? project.battle }

   override func pick(_ entry: String) -> Bool
   {
      guard let path = read_folder().paths.first(where: { $0 == entry || name(of: $0) == entry }) else
      {
         return false
      }

      select(path)
      return true
   }

   /// The folder may have changed while another page was shown.
   override func appear() { folder = nil }

   override func leave() { typed.finish() }
   override func stop() { job?.stop() }

   // -- scenarios ----------------------------------------------------------------------------------------------------

   /// The picked scenario's document, or nil when there is none or its file is no scenario.
   var document_of_scenario: Document? { selected.flatMap { try? project.scenario($0) } }

   private func name(of path: String) -> String { BenchScenario.relative_name(project, path) }

   private func read_folder() -> Folder
   {
      let revisions = project.scenarios.values.map(\.revision)

      if let folder, folder.revisions == revisions
      {
         return folder
      }

      let found = BenchScenario.paths(project)

      // One made here may say something else in its file than what makes it a scenario.
      let paths = found + project.scenarios.keys.filter { !found.contains($0) && Files.exists($0) }
      let (generators, problem) = BenchGenerators.names(project)
      let read = Folder(paths: paths, outdated: BenchFollow.outdated(project), generators: generators,
                        generator_problem: problem, revisions: revisions)
      folder = read
      return read
   }

   private func select(_ path: String?)
   {
      typed.finish()
      show(path)
      refresh()
   }

   private func show(_ path: String?)
   {
      typed.drop()
      (selected, draft, party, rows) = (path, nil, 0, [:])
      outcome = nil

      // A scenario names the generator its expected transcript was made with.
      generator = document_of_scenario.map { BenchScenario.generator($0.data) } ?? BenchLanguage.DEFAULT_RNG
   }

   private func scenarios_view(_ folder: Folder) -> Node
   {
      let entries = folder.paths.map { path in
         ListEntry(path, name(of: path) + (project.scenarios[path]?.dirty == true ? " *" : ""))
      }
      let list = EntryList(entries, selected: selected) { [weak self] in self?.select($0) }
      let is_unsaved = document_of_scenario?.dirty == true

      return .column(
         .label("Scenarios (bench/)", .heading),
         Node(.list(list)).with(key: Key.SCENARIOS, fills: true),
         .row(.button("New…") { [weak self] in self?.add_scenario() }
                 .with(tip: "A scenario from the battle data's parties"),
              .button("Reload") { [weak self] in
                 self?.folder = nil
                 self?.refresh()
              }.with(tip: "Read the bench folder again")),
         .button("Save scenario") { [weak self] in self?.save_scenario() }
            .with(tip: "Write the scenario's file", enabled: is_unsaved || typed.text != nil),
         folder.outdated.isEmpty ? nil : .button("Migrate scenarios") { [weak self] in self?.migrate_scenarios() }
            .with(tip: "Rename the retired poke keys (status_turns -> status_counter, escalation -> status_aux) in " +
                       "every scenario; Save all writes them"))
   }

   private func add_scenario()
   {
      guard let name = ask("New scenario", "Name (bench/NAME.json):") else
      {
         return
      }

      var made: Document?

      if step("New scenario", { made = try BenchScenario.create(project, name) }), let made
      {
         folder = nil
         select(made.path)
      }
   }

   private func save_scenario()
   {
      typed.finish()

      if let document = document_of_scenario, step("Save scenario", { try document.save() })
      {
         say("Saved \(Files.name(of: document.path))")
      }
   }

   private func migrate_scenarios()
   {
      typed.finish()
      var done: [String] = []

      if step("Migrate scenarios", { done = try BenchFollow.migrate(project) })
      {
         say(done.isEmpty ? "No scenario to migrate"
                          : "Migrated \(done.count) poke key(s); Save all writes them")
      }
   }

   // -- runs after a save --------------------------------------------------------------------------------------------

   /// Listens to every file a run reads, once each.
   private func watch()
   {
      for document in project.documents + project.scenarios.values
         where watched.insert(ObjectIdentifier(document)).inserted
      {
         document.listen { [weak self, weak document] in
            if document?.dirty == false
            {
               self?.saved()
            }
         }
      }
   }

   private func saved()
   {
      guard runs_on_save else
      {
         return
      }

      waiting?.cancel()
      waiting = host.later(BenchPanel.SAVE_PAUSE) { [weak self] in
         if let self, job == nil, runs_on_save
         {
            run()
         }
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let folder = read_folder()

      if selected.map(folder.paths.contains) != true, selected != nil || !folder.paths.isEmpty
      {
         show(folder.paths.first)
      }

      watch()
      look_for_toolchain()
      let form = selected.map { form_view($0).with(width: BenchPanel.FORM_WIDTH) } ??
                 .column(.label("No scenario yet: New… makes one of the battle data's parties.", .muted))
                    .with(width: BenchPanel.FORM_WIDTH)

      return .column(
         missing?.isEmpty == false ? .row(.label(BenchToolchain.text(missing!), .warning)
                                             .with(key: Key.TOOLCHAIN, fills: true),
                                          .button("Check again") { [weak self] in self?.check_toolchain() }
                                             .with(tip: "Look for CMake and a compiler")) : nil,
         .split(is_horizontal: true, scenarios_view(folder).with(width: BenchPanel.SCENARIOS_WIDTH), form,
                run_view(folder.generators, folder.generator_problem).with(fills: true)).with(fills: true),
         compile_line)
   }
}
