// Runs of the picked scenario: what they wrote and how it compares with the expected transcript.
extension BenchPanel
{
   /// The kinds of records the event list can leave out.
   enum Filter: String, CaseIterable
   {
      case transcript = "Transcript"
      case draws = "RNG"
      case steps = "VM"
      case events = "Events"
      case other = "Other"

      static let STARTING = Set(allCases).subtracting([.events])

      var kinds: [String]
      {
         switch self
         {
            case .transcript: ["line"]
            case .draws: ["rng"]
            case .steps: ["vm"]
            case .events: ["event"]
            case .other: ["request", "trapped", "note", "stop", "error"]
         }
      }
   }

   /// The events shown, with their cells.
   struct EventRows
   {
      let events: [BenchRun.Event]
      let cells: [[DataTable.Cell]]
   }

   private enum Column
   {
      static let INDEX_WIDTH = 50.0
      static let NUMBER_WIDTH = 45.0
      static let KIND_WIDTH = 65.0
   }

   private static let GENERATOR_TIP = "default: the engine's generator; others: the ones the reference repo declares"
   private static let EVENTS_TRACE = "events"

   /// The traces every run asks for; the event list leaves out what isn't wanted.
   private static let USUAL_TRACES = ["rng", "vm"]

   /// The mark of a transcript line with draws before it.
   private static let DRAW_COLOR = Color8(0xF6, 0xE3, 0x9A)
   private static let KIND_STYLES: [String: TextStyle] = ["error": .error, "note": .warning, "trapped": .warning,
                                                          "event": .muted]

   private var is_running: Bool { job != nil }

   // -- what it shows ------------------------------------------------------------------------------------------------

   func run_view(_ generators: [String], _ problem: String?) -> Node
   {
      let document = document_of_scenario
      let can_run = document != nil && missing?.isEmpty != false && !is_running
      let can_check = can_run && document.flatMap(BenchScenario.expected_path) != nil
      let names = generators + (generators.contains(generator) ? [] : [generator])

      let filters = Filter.allCases.map { filter in
         Node.check(filter.rawValue, self.filters.contains(filter)) { [weak self] in self?.set(filter, $0) }
      }

      return .column(
         .row(.choice(Key.GENERATOR, names, generator) { [weak self] in
                 self?.generator = $0
                 self?.refresh()
              }.with(tip: BenchPanel.GENERATOR_TIP),
              .button("Run", is_primary: true) { [weak self] in self?.run() }
                 .with(tip: "Build the bench from the saved battle data and run", enabled: can_run),
              .button("Cancel") { [weak self] in self?.stop() }
                 .with(tip: "Stop the build or the run", enabled: is_running),
              .check("Run on save", runs_on_save) { [weak self] in
                 self?.runs_on_save = $0
                 self?.refresh()
              }),
         problem.map { .label("Only the engine's generator: \($0)", .warning) },
         .label(progress).with(key: Key.PROGRESS),
         .row(filters + [.text(Key.FILTER, words, placeholder: "owner, hook or text") { [weak self] in
            self?.words = $0
            self?.events = nil
            self?.refresh()
         }.with(fills: true)]),
         events_view.with(fills: true),
         .row(.button("Save as expected") { [weak self] in self?.save_expected() }
                 .with(tip: "Save the scenario and its transcript as a regression test (NAME.expected.txt)",
                       enabled: is_run_of(document) && last_run?.is_ok == true && !is_running),
              .button("Check") { [weak self] in self?.run(check: true) }
                 .with(tip: "Run and compare the transcript with the expected one", enabled: can_check)),
         outcome.map { .label($0.text, $0.style).with(key: Key.OUTCOME) })
   }

   private func set(_ filter: Filter, _ is_on: Bool)
   {
      if is_on
      {
         filters.insert(filter)
      }
      else
      {
         filters.remove(filter)
      }

      events = nil
      refresh()
   }

   // -- the event list -----------------------------------------------------------------------------------------------

   private func shown_events() -> EventRows
   {
      if let events
      {
         return events
      }

      let wanted = words.trimmed.lowercased()
      let found = last_run?.events(Set(filters.flatMap(\.kinds))) ?? []
      let shown = wanted.isEmpty ? found : found.filter { $0.text.lowercased().contains(wanted) }
      let rows = EventRows(events: shown, cells: shown.map(BenchPanel.cells))
      events = rows
      return rows
   }

   private var events_view: Node
   {
      let rows = shown_events()
      let columns = [DataTable.Column("#", width: Column.INDEX_WIDTH),
                     DataTable.Column("Turn", width: Column.NUMBER_WIDTH),
                     DataTable.Column("Draws", width: Column.NUMBER_WIDTH),
                     DataTable.Column("Kind", width: Column.KIND_WIDTH), DataTable.Column("What happened")]

      return Node(.table(DataTable(columns, rows.cells, activate: { [weak self] in
         self?.open_trace(rows.events[$0])
      }))).with(key: Key.EVENTS)
   }

   private static func cells(_ event: BenchRun.Event) -> [DataTable.Cell]
   {
      let has_draws = event.draws > 0
      var draws = DataTable.Cell(has_draws ? String(event.draws) : "", swatch: has_draws ? DRAW_COLOR : nil)
      draws.tip = has_draws ? "\(event.draws) random draw(s) before this line" : nil

      var text = DataTable.Cell(event.text, KIND_STYLES[event.kind] ?? .normal)

      if let position = BenchRun.position(event.record)
      {
         if !position.file.isEmpty
         {
            text.tip = "Activate to open the source line in Logic > Effects"
         }
         else if !position.template.isEmpty
         {
            text.tip = "Code of the \(position.template) template (no source line): activate to open the owner in " +
                       "Logic > Effects"
         }
      }

      return [DataTable.Cell(String(event.index)), DataTable.Cell(String(event.turn)), draws,
              DataTable.Cell(event.kind), text]
   }

   /// Shows the owner of a step or draw on the Effects page, at its place in the source.
   private func open_trace(_ event: BenchRun.Event)
   {
      guard let position = BenchRun.position(event.record), !position.owner.isEmpty else
      {
         return
      }

      let has_source = (try? project.effect_source(position.file)) != nil
      let entry = has_source ? EffectsPanel.entry(position.owner, position.file, line: position.line,
                                                  column: max(position.column, 1)) : position.owner

      if !on_show(BattlePage.EFFECTS, entry)
      {
         say("\(position.owner): not in the Effects page's owners")
      }
      else if !has_source
      {
         // Code the compiler made has no line in the sources.
         let what = !position.template.isEmpty ? "the \(position.template) template"
                    : position.file.isEmpty ? "generated code" : position.file
         say("\(position.owner) \(position.hook) pc \(position.pc): \(what) (no source line to show)")
      }
   }

   // -- running ------------------------------------------------------------------------------------------------------

   /// Looks once for what the build needs.
   func look_for_toolchain()
   {
      if missing == nil
      {
         missing = []
         check_toolchain()
      }
   }

   /// Looks for what the build needs; programs are started for it, so it is done beside the window.
   func check_toolchain()
   {
      let (find, threads) = (find_missing, threads)
      threads.away { [weak self] in
         let found = find()
         threads.back { [weak self] in
            if let self, missing != found
            {
               missing = found
               refresh()
            }
         }
      }
   }

   private func traces() -> [String]
   {
      let asks_events = document_of_scenario.map { BenchScenario.traces($0.data).contains(BenchPanel.EVENTS_TRACE) }
      let has_events = filters.contains(.events) || asks_events == true
      return BenchPanel.USUAL_TRACES + (has_events ? [BenchPanel.EVENTS_TRACE] : [])
   }

   /// Builds the bench and runs the picked scenario.
   /// - Parameter check: also says so when there is no expected transcript to compare with.
   func run(check: Bool = false)
   {
      typed.finish()

      guard let document = document_of_scenario, job == nil else
      {
         return
      }

      if let missing, !missing.isEmpty
      {
         progress = BenchToolchain.text(missing)
         refresh()
         return
      }

      if project.documents.contains(where: \.dirty)
      {
         say("The bench runs the battle data as saved: save to include the unsaved edits.")
      }

      let started = BenchJob(make_runner(), threads)
      (job, progress, outcome) = (started, "starting…", nil)
      refresh()
      started.start(project, document.data.copy(), generator: generator, traces: traces(), on_progress: { [weak self] in
         self?.progress = $0
         self?.refresh()
      }, on_end: { [weak self, path = document.path] in self?.ended($0, path, check) })
   }

   private func ended(_ result: Result<BenchRun, Error>, _ path: String, _ check: Bool)
   {
      job = nil

      switch result
      {
         case .success(let run):
            (last_run, run_path, events) = (run, path, nil)
            progress = run.errors.isEmpty ?
               "Ran with the \(run.generator) generator: \(run.records(of: "line").count) transcript lines, " +
               "\(run.records(of: "rng").count) draws, \(run.records(of: "vm").count) VM steps."
               : run.errors.joined(separator: "; ")

            compare(always: check)

         case .failure(let error) where error is BenchCancelled:
            progress = "Cancelled."

         case .failure(let error):
            let lack = error as? BenchRunner.ToolchainMissing
            missing = lack?.missing ?? missing
            progress = lack.map(\.message) ?? "Failed: \(TurquoiseCore.words(for: error))"
      }

      refresh()
   }

   /// Whether the last run was of a scenario; another one may have been picked since.
   private func is_run_of(_ document: Document?) -> Bool { document != nil && run_path == document?.path }

   // -- the expected transcript --------------------------------------------------------------------------------------

   /// Compares the last run with the scenario's expected transcript.
   private func compare(always: Bool)
   {
      guard let document = document_of_scenario, let last_run, is_run_of(document) else
      {
         outcome = nil
         return
      }

      guard let path = BenchScenario.expected_path(document) else
      {
         outcome = always ? ("No expected transcript yet: Save as expected makes one.", .muted) : nil
         return
      }

      let name = Files.name(of: path)

      guard let expected = try? BenchScenario.expected_text(document) else
      {
         outcome = ("The expected transcript \(name) is missing.", .error)
         return
      }

      let differences = BenchScenario.differences(expected, last_run.transcript, name)
      outcome = differences.isEmpty ? ("PASS: the transcript matches \(name)", .normal)
                                    : ("FAIL: " + differences.joined(separator: "\n"), .error)
   }

   private func save_expected()
   {
      typed.finish()

      guard let document = document_of_scenario, let last_run, last_run.is_ok,
            is_run_of(document) else
      {
         return
      }

      var saved = ""

      if step("Save as expected", { saved = try BenchScenario.save_expected(document, last_run.transcript) })
      {
         say("Saved \(Files.name(of: document.path)) and \(Files.name(of: saved))")
         compare(always: false)
         refresh()
      }
   }
}
