import XCTest
@testable import TurquoiseCore

/// The Bench page with a bench that isn't built, and once with the engine's own.
final class BenchPanelTests: XCTestCase
{
   private typealias Key = BenchPanel.Key

   /// A bench that writes what it is told, or fails.
   private final class FakeBench: BenchRunning, @unchecked Sendable
   {
      var output = ""
      var error: Error?
      var generator: String?
      var traces: [String] = []
      var scenario = JsonObject()
      var is_stopped = false

      func build_and_run(_ project: BattleProject, _ scenario: JsonObject, generator: String?, traces: [String],
                         progress: BenchRunner.Progress?) throws -> BenchRun
      {
         (self.scenario, self.generator, self.traces) = (scenario, generator, traces)
         progress?(.build, "compiling")

         if let error
         {
            throw error
         }

         return try BenchRun(output, generator: generator ?? "")
      }

      func stop() { is_stopped = true }
   }

   /// Work that waits until the test lets it run.
   private final class Queue
   {
      var work: [GamePlugins.Threads.Work] = []
      var threads: GamePlugins.Threads { .init(away: { [weak self] in self?.work.append($0) }, back: { $0() }) }

      func run()
      {
         let due = work
         work = []
         due.forEach { $0() }
      }
   }

   private static let OUTPUT = """
      {"t": "bench", "rng": "default"}
      {"t": "rng", "n": 1, "value": 7, "phase": "order", "turn": 1}
      {"t": "line", "text": "Wisp used Nudge!", "turn": 1}
      {"t": "vm", "op": "damage", "owner": "move Nudge", "hook": "hit", "pc": 2, "file": "FILE", "line": 3, "column": 7}
      {"t": "vm", "op": "add", "owner": "move Nudge", "hook": "hit", "pc": 4, "template": "drain"}
      {"t": "event", "kind": "damage", "battler": 1}
      {"t": "note", "message": "a note"}
      {"t": "stop", "reason": "end"}
      """
   private static let TRANSCRIPT = "Wisp used Nudge!\n"

   private var battle: TestBattle!
   private var driver: BattlePanelDriver<BenchPanel>!
   private var bench = FakeBench()
   private var queue = Queue()
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws
   {
      battle = try TestBattle()
      try battle.add_code("move", TestBattle.MOVE, "move \"Nudge\" {\n   hit {\n      damage;\n   }\n}")
      try project.edit("Conditions")
      {
         _ = try ConditionEdits.add(project, "status", "burn")
         _ = try ConditionEdits.add(project, "weather", "rain")
         _ = try BattleEntries.add(project, "traits", "Bold")
         _ = try BattleEntries.add(project, "parties", "Rival")
      }
      try project.save_all()
      bench = FakeBench()
      bench.output = BenchPanelTests.OUTPUT.replacingOccurrences(of: "FILE", with: project.effect_paths[0])
      queue = Queue()
      driver = BattlePanelDriver(project)
      driver.page.threads = queue.threads
      driver.page.make_runner = { [bench] in bench }
      driver.page.find_missing = { [] }
   }

   override func tearDown() { (driver, battle) = (nil, nil) }

   /// Makes a scenario with the page; both parties list their members themselves.
   private func add(_ name: String = "first") throws
   {
      driver.host.answer(.text(name))
      try driver.view.press("New…")
      queue.run()
   }

   private var scenario: JsonObject { driver.page.document.data }
   private func parties() -> [JsonObject] { scenario.objects("parties") }

   // -- scenarios ----------------------------------------------------------------------------------------------------

   func test_scenarios_are_made_picked_saved_and_read_again() throws
   {
      XCTAssertTrue(driver.shows("No scenario yet"))
      try add()
      try add("second")
      XCTAssertEqual(try driver.view.list(Key.SCENARIOS).entries.map(\.text), ["bench/first.json", "bench/second.json"])
      XCTAssertEqual(driver.page.selected.map(Files.name), "second.json")
      XCTAssertEqual(driver.is_enabled("Save scenario"), false)

      try driver.view.enter("Name", "A duel")
      XCTAssertEqual(try driver.view.list(Key.SCENARIOS).entries.map(\.text),
                     ["bench/first.json", "bench/second.json *"])
      try driver.view.press("Save scenario")
      XCTAssertFalse(driver.page.document.dirty)
      XCTAssertEqual(driver.said.last, "Saved second.json")

      let folder = BenchScenario.folder(project)
      try Files.write(Files.join(folder, "third.json"), Files.read(Files.join(folder, "first.json")))
      try Files.write(Files.join(folder, "torn.json"), Array("{".utf8))
      XCTAssertEqual(try driver.view.list(Key.SCENARIOS).entries.count, 2)
      try driver.view.press("Reload")
      XCTAssertEqual(try driver.view.list(Key.SCENARIOS).entries.count, 4)

      XCTAssertTrue(driver.page.pick("bench/torn.json"))
      XCTAssertTrue(driver.text(Key.PROBLEM)?.hasPrefix("torn.json: ") == true)
      XCTAssertTrue(driver.page.document === project.battle)
      XCTAssertFalse(driver.page.pick("bench/fourth.json"))

      driver.host.answer(.text("first"))
      try driver.view.press("New…")
      XCTAssertTrue(driver.host.asked.last?.contains("already exists") == true)
   }

   func test_former_keys_are_renamed() throws
   {
      try add()
      XCTAssertNil(driver.is_enabled("Migrate scenarios"))
      let document = driver.page.document
      try document.edit("Old") { document.data["pokes"] = [["party": 0, "member": 0, "status_turns": 2]] }
      try driver.view.press("Migrate scenarios")
      XCTAssertEqual(scenario.objects("pokes")[0].integer("status_counter"), 2)
      XCTAssertTrue(driver.said.last?.hasPrefix("Migrated 1") == true)
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   func test_every_general_field_is_written() throws
   {
      try add()
      let view = { [driver] in driver!.view }
      try view().enter("Name", " A duel ")
      try view().enter("Description", "Two of them")
      let format = try XCTUnwrap(project.names_of("formats").first)
      try view().pick("Format", format)
      try view().enter("Seed", BenchLanguage.HIGHEST_SEED)
      try view().tick("No escape", true)
      try view().tick("Owner texts (the effect logic's texts, volatile and side events)", true)
      try view().pick("Weather", "rain")
      try view().enter("Weather turns", 4)
      try view().pick("Stop", "turns")
      try view().enter("after", 3)
      try view().tick("vm", true)

      let data = scenario
      XCTAssertEqual(data.text("name"), "A duel")
      XCTAssertEqual(data.text("description"), "Two of them")
      XCTAssertEqual(data.text("format"), format)
      XCTAssertEqual(data.integer("seed"), BenchLanguage.HIGHEST_SEED)
      XCTAssertEqual(data["no_escape"], true)
      XCTAssertEqual(data["owner_texts"], true)
      XCTAssertEqual(data["field"], ["weather": "rain", "weather_turns": 4])
      XCTAssertEqual(data["stop"], ["turns": 3])
      XCTAssertEqual(data["trace"], ["vm": true])
      XCTAssertEqual(driver.page.document.undo_label, "Scenario traces")

      // What is put back leaves nothing behind.
      try view().enter("Description", "")
      try view().pick("Format", "(default)")
      try view().tick("No escape", false)
      try view().tick("Owner texts (the effect logic's texts, volatile and side events)", false)
      try view().pick("Weather", "(none)")
      try view().enter("Weather turns", 0)
      try view().pick("Stop", "end")
      try view().tick("vm", false)
      XCTAssertEqual(Set(scenario.keys), ["schema", "name", "seed", "parties"])
      XCTAssertThrowsError(try view().enter("after", 3))
   }

   func test_parties_and_members_are_changed() throws
   {
      try add()
      try driver.view.press("Add party")
      XCTAssertEqual(parties().count, 3)
      XCTAssertEqual(parties()[2].objects("members").count, 1)
      try driver.view.press("Add member")
      XCTAssertEqual(parties()[2].objects("members").count, 2)

      let members = try driver.view.table("members")
      for (column, text) in [(0, TestBattle.OTHER_SPECIES), (1, "7"), (2, "-"), (3, "Bold"), (4, "Nudge, -"), (5, "9"),
                             (6, "burn")]
      {
         members.commit(1, column, text)
      }
      XCTAssertEqual(Json.object(parties()[2].objects("members")[1]),
                     ["species": "Ember", "level": 7, "item": .null, "trait": "Bold", "moves": ["Nudge", .null],
                      "hp": 9, "status": "burn"])
      try driver.view.press("Remove member")
      XCTAssertEqual(parties()[2].objects("members").count, 1)

      let table = try driver.view.table("parties")
      table.commit(2, 0, "0")
      table.commit(2, 1, "human")
      table.commit(2, 2, "unowned")
      XCTAssertEqual(parties()[2].integer("side"), 0)
      XCTAssertEqual(parties()[2].text("controller"), "human")
      XCTAssertEqual(parties()[2].array("flags")?.texts, ["unowned"])

      // A party of the data shows its members, which can't be changed here.
      table.commit(2, 3, "Rival")
      XCTAssertEqual(parties()[2].text("data"), "Rival")
      XCTAssertFalse(parties()[2].has("members"))
      XCTAssertTrue(driver.shows("the data's 'Rival' (read only"))
      XCTAssertEqual(driver.is_enabled("Add member"), false)

      // Without the data's it gets a copy of them.
      table.commit(2, 3, "")
      XCTAssertEqual(parties()[2].objects("members").count, project.rows("parties")[0].objects("members").count)

      try driver.view.table("parties").select(0)
      XCTAssertTrue(driver.shows("Members of party 0"))
      try driver.view.press("Remove party")
      XCTAssertEqual(parties().count, 2)
      XCTAssertEqual(driver.page.document.undo_label, "Remove party")
   }

   func test_pokes_are_changed_and_a_wrong_cell_stays() throws
   {
      try add()
      try driver.view.press("Add poke")
      let pokes = try driver.view.table("pokes")
      XCTAssertEqual(pokes.columns.count, BenchText.POKE_COLUMNS.count)
      let texts = ["1", "0", "5", "burn", "2", "1", "confusion 2", "Tonic", "dizzy", "attack +2", "uses 3/3"]

      for (column, text) in texts.enumerated()
      {
         try driver.view.table("pokes").commit(0, column, text)
      }

      XCTAssertEqual(scenario["pokes"], [["party": 1, "member": 0, "hp": 5, "status": "burn", "status_counter": 2,
                                          "status_aux": 1, "counters": ["confusion": 2], "item": "Tonic",
                                          "volatiles": ["dizzy"], "stages": ["attack": 2],
                                          "resources": ["uses": [3, 3]]]])

      pokes.commit(0, 2, "many")
      XCTAssertEqual(try driver.rows("pokes")[0][2], "many")
      XCTAssertEqual(driver.text(Key.PROBLEM), "row 1: hp: 'many' is not a number")
      XCTAssertEqual(scenario.objects("pokes")[0].integer("hp"), 5)

      // Another change goes along once the cell can be read.
      try driver.view.enter("Seed", 9)
      XCTAssertEqual(scenario.integer("seed"), 1)
      pokes.commit(0, 2, "6")
      XCTAssertEqual(scenario.integer("seed"), 9)
      XCTAssertEqual(scenario.objects("pokes")[0].integer("hp"), 6)

      try driver.view.press("Remove poke")
      XCTAssertEqual(scenario.objects("pokes").count, 0)
      XCTAssertEqual(driver.is_enabled("Remove poke"), false)
   }

   func test_choices_and_answers_are_written_after_a_pause() throws
   {
      try add()
      try driver.view.code(Key.CHOICES).commit("first\nmove 2 @1 | run")
      XCTAssertFalse(scenario.has("choices"))
      driver.host.run_waiting()
      XCTAssertEqual(scenario["choices"], ["first", [["move": 2, "target": 1], "run"]])

      try driver.view.code(Key.ANSWERS).commit("learn_move 0")
      driver.page.leave()
      XCTAssertEqual(scenario["answers"], [["learn_move": 0]])
      XCTAssertEqual(driver.page.document.undo_label, "Choices and answers")

      try driver.view.code(Key.CHOICES).commit("jump")
      driver.host.run_waiting()
      XCTAssertEqual(try driver.view.code(Key.CHOICES).text, "jump")
      XCTAssertTrue(driver.text(Key.PROBLEM)?.hasPrefix("choices line 1: ") == true)
   }

   func test_names_the_battle_does_not_have_are_told() throws
   {
      try add()
      let document = driver.page.document
      try document.edit("Odd") { document.data["format"] = "odd" }
      XCTAssertEqual(driver.chosen("Format"), "odd")
      XCTAssertTrue(driver.text(Key.PROBLEM)?.contains("odd") == true)
   }

   // -- runs ---------------------------------------------------------------------------------------------------------

   func test_a_run_fills_the_event_list() throws
   {
      try add()
      try driver.view.press("Run")
      XCTAssertEqual(driver.text(Key.PROGRESS), "starting…")
      XCTAssertEqual(driver.is_enabled("Run"), false)
      try driver.view.press("Cancel")
      XCTAssertTrue(bench.is_stopped)
      queue.run()

      XCTAssertEqual(driver.text(Key.PROGRESS),
                     "Ran with the default generator: 1 transcript lines, 1 draws, 2 VM steps.")
      XCTAssertEqual(bench.traces, ["rng", "vm"])
      XCTAssertEqual(bench.scenario, scenario)
      XCTAssertEqual(try driver.rows(Key.EVENTS).map { $0[3] }, ["rng", "line", "vm", "vm", "note", "stop"])
      XCTAssertEqual(try driver.rows(Key.EVENTS)[1], ["2", "1", "1", "line", "Wisp used Nudge!"])
      XCTAssertNotNil(try driver.view.table(Key.EVENTS).rows[1][2].swatch)

      for name in ["RNG", "VM", "Other"]
      {
         try driver.view.tick(name, false)
      }
      try driver.view.tick("Events", true)
      XCTAssertEqual(try driver.rows(Key.EVENTS).map { $0[3] }, ["line", "event"])
      try driver.view.tick("Transcript", false)
      XCTAssertEqual(try driver.rows(Key.EVENTS).map { $0[3] }, ["event"])

      try driver.view.tick("VM", true)
      try driver.view.enter(Key.FILTER, "DRAIN")
      XCTAssertEqual(try driver.rows(Key.EVENTS).count, 0)
      try driver.view.enter(Key.FILTER, "move nudge")
      XCTAssertEqual(try driver.rows(Key.EVENTS).count, 2)

      try driver.view.press("Run")
      queue.run()
      XCTAssertEqual(bench.traces, ["rng", "vm", "events"])
   }

   func test_a_step_opens_its_source() throws
   {
      try add()
      try driver.view.press("Run")
      queue.run()
      let table = try driver.view.table(Key.EVENTS)
      table.activate(2)
      table.activate(3)
      table.activate(0)
      XCTAssertEqual(driver.shown, ["effects move:Nudge\t\(project.effect_paths[0])\t3\t7", "effects move:Nudge"])
      XCTAssertEqual(driver.said.last, "move:Nudge hit pc 4: the drain template (no source line to show)")

      driver.can_show = false
      table.activate(2)
      XCTAssertEqual(driver.said.last, "move:Nudge: not in the Effects page's owners")
   }

   func test_a_transcript_is_kept_and_compared() throws
   {
      try add()
      XCTAssertEqual(driver.is_enabled("Check"), false)
      XCTAssertEqual(driver.is_enabled("Save as expected"), false)
      try driver.view.press("Run")
      queue.run()
      try driver.view.press("Save as expected")
      XCTAssertEqual(scenario.text("expect"), "first.expected.txt")
      XCTAssertEqual(try BenchScenario.expected_text(driver.page.document), BenchPanelTests.TRANSCRIPT)
      XCTAssertEqual(driver.text(Key.OUTCOME), "PASS: the transcript matches first.expected.txt")

      bench.output = bench.output.replacingOccurrences(of: "used Nudge!", with: "fainted!")
      try driver.view.press("Check")
      queue.run()
      XCTAssertTrue(driver.text(Key.OUTCOME)?.hasPrefix("FAIL: first.expected.txt:1") == true)

      try FileManager.default.removeItem(atPath: XCTUnwrap(BenchScenario.expected_path(driver.page.document)))
      try driver.view.press("Check")
      queue.run()
      XCTAssertEqual(driver.text(Key.OUTCOME), "The expected transcript first.expected.txt is missing.")

      // The run was another scenario's: its transcript is not kept for this one.
      try add("second")
      XCTAssertEqual(driver.is_enabled("Save as expected"), false)
      XCTAssertNil(driver.text(Key.OUTCOME))
   }

   func test_failed_runs_say_why() throws
   {
      try add()
      bench.error = BenchCancelled()
      try driver.view.press("Run")
      queue.run()
      XCTAssertEqual(driver.text(Key.PROGRESS), "Cancelled.")

      bench.error = DocumentError("no luck")
      try driver.view.press("Run")
      queue.run()
      XCTAssertEqual(driver.text(Key.PROGRESS), "Failed: no luck")

      bench.error = nil
      bench.output = "{\"t\": \"error\", \"where\": \"parties\", \"message\": \"odd\"}"
      try driver.view.press("Run")
      queue.run()
      XCTAssertEqual(driver.text(Key.PROGRESS), "parties: odd")
      XCTAssertEqual(driver.is_enabled("Save as expected"), false)
   }

   func test_missing_tools_are_told() throws
   {
      let lack = BenchRunner.ToolchainMissing(missing: ["CMake"])
      try add()
      bench.error = lack
      try driver.view.press("Run")
      queue.run()
      XCTAssertEqual(driver.text(Key.TOOLCHAIN), lack.message)
      XCTAssertEqual(driver.is_enabled("Run"), false)

      try driver.view.press("Check again")
      queue.run()
      XCTAssertNil(driver.text(Key.TOOLCHAIN))
      XCTAssertEqual(driver.is_enabled("Run"), true)
   }

   func test_a_save_runs_the_scenario_again() throws
   {
      try add()
      try driver.view.tick("Run on save", true)
      try driver.view.enter("Seed", 5)
      try driver.view.press("Save scenario")
      XCTAssertNotEqual(driver.text(Key.PROGRESS), "starting…")
      driver.host.run_waiting()
      queue.run()
      XCTAssertEqual(bench.scenario.integer("seed"), 5)

      try project.edit("Name") { _ = try BattleEntries.add(project, "items", "Salve") }
      bench.scenario = JsonObject()
      try project.save_all()
      driver.host.run_waiting()
      queue.run()
      XCTAssertEqual(bench.scenario.integer("seed"), 5)
   }

   func test_a_scenario_picks_its_generator_and_unsaved_data_is_told() throws
   {
      try add()
      let document = driver.page.document
      try document.edit("Generator") { document.data["rng"] = "other" }
      XCTAssertTrue(driver.page.pick("bench/first.json"))
      XCTAssertEqual(driver.chosen(Key.GENERATOR), "other")
      try driver.view.pick(Key.GENERATOR, "default")

      try project.edit("Name") { _ = try BattleEntries.add(project, "items", "Salve") }
      try driver.view.press("Run")
      queue.run()
      XCTAssertEqual(bench.generator, "default")
      XCTAssertTrue(driver.said.contains { $0.hasPrefix("The bench runs the battle data as saved") })
   }

   func test_closing_the_page_stops_its_run() throws
   {
      try add()
      try driver.view.press("Run")
      driver = nil
      XCTAssertTrue(bench.is_stopped)
   }

   // -- the engine's own bench ---------------------------------------------------------------------------------------

   /// Builds the bench for a copy of the engine's Starter sample and compares one of its scenarios; it takes a minute.
   func test_the_engine_runs_a_scenario() throws
   {
      let engine = ProcessInfo.processInfo.environment["TURQUOISE_TEST_ENGINE"] ?? ""
      try XCTSkipIf(!Files.is_folder(engine), "TURQUOISE_TEST_ENGINE names no engine")
      try XCTSkipIf(!BenchToolchain.missing().isEmpty, "the bench's tools are missing")
      let folder = Files.join(battle.folder, "starter")
      try FileManager.default.copyItem(atPath: Files.join(engine, "samples/starter"), toPath: folder)
      try FileManager.default.createDirectory(atPath: Files.join(folder, "bench"), withIntermediateDirectories: true)
      let scenario = try JsonText.load(Files.join(engine, "tests/bench/starter/rival_novice.json"))
      scenario.remove("expect")
      try JsonText.save(Files.join(folder, "bench/rival.json"), .object(scenario))
      setenv("CAPSULE_ENGINE", engine, 1)
      defer { unsetenv("CAPSULE_ENGINE") }

      let sample = try BattleProject.open(Files.join(folder, "battle.json"))
      let real = BattlePanelDriver<BenchPanel>(sample)
      real.page.threads = .at_once
      try real.view.press("Run")
      XCTAssertTrue(real.text(Key.PROGRESS)?.hasPrefix("Ran with the default generator") == true,
                    real.text(Key.PROGRESS) ?? "")
      XCTAssertFalse(try real.rows(Key.EVENTS).isEmpty)
      try real.view.press("Save as expected")
      try real.view.press("Check")
      XCTAssertTrue(real.text(Key.OUTCOME)?.hasPrefix("PASS") == true)
   }
}
