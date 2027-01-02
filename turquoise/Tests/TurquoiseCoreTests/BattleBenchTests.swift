import XCTest
@testable import TurquoiseCore

/// Test battles and test saves.
final class BattleBenchTests: XCTestCase
{
   private var battle: TestBattle!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws { battle = try TestBattle() }
   override func tearDown() { battle = nil }

   func test_a_new_scenario_is_listed_and_follows_a_renamed_species() throws
   {
      let scenario = try BenchScenario.create(project, "first")
      XCTAssertEqual(BenchScenario.paths(project).map { BenchScenario.relative_name(project, $0) }, ["bench/first.json"])

      try project.edit("Rename") { _ = try BattleEntries.rename(project, "species", TestBattle.SPECIES, to: "Glow") }
      let member = scenario.data.objects("parties")[0].objects("members")[0]
      XCTAssertEqual(member.text("species"), "Glow")
   }

   func test_scenarios_that_name_a_condition_are_found() throws
   {
      try project.edit("Add") { _ = try ConditionEdits.add(project, "status", "burn") }
      let scenario = try BenchScenario.create(project, "first")
      try scenario.edit("Status")
      {
         scenario.data["pokes"] = [["party": 0, "member": 0, "status": "burn"],
                                   ["party": 1, "member": 0, "resources": ["hp": 3]]]
      }
      try scenario.save()

      XCTAssertEqual(ScenarioUses.of_condition(project, "status", "burn"), ["bench/first.json: pokes[0].status"])
      XCTAssertEqual(ScenarioUses.of_resource(project, "hp"), ["bench bench/first.json poke 1"])
      XCTAssertEqual(ScenarioUses.of_condition(project, "status", "chill"), [])
   }

   func test_a_benchs_output_is_read() throws
   {
      let output = """
         {"t": "bench", "rng": "default"}
         {"t": "line", "text": "A new turn", "turn": 1}
         {"t": "stop", "reason": "end"}
         """
      let run = try BenchRun(output)
      XCTAssertTrue(run.is_ok)
      XCTAssertEqual(run.transcript, "A new turn\n")
   }

   func test_a_test_save_holds_what_was_put_in() throws
   {
      try project.edit("Bag and boxes")
      {
         _ = try PocketEdits.add(project, "goods")
         try InventoryEdits.set(project, TestBattle.ITEM, "pocket", "goods")
         try StorageEdits.enable(project, count: 2)
      }
      let save = try TestSave.create(project, "start")

      try save.change("Fill")
      {
         XCTAssertEqual(try save.put(TestBattle.ITEM, 3), 3)
         XCTAssertEqual(try save.put_creature(TestBattle.SPECIES, level: TestBattle.LEVEL), 0)
      }
      XCTAssertEqual(save.bag["goods"]?.first?.count, 3)
      XCTAssertEqual(save.boxed.map(\.species), [TestBattle.SPECIES])
      XCTAssertEqual(try save.problems(), [])
      XCTAssertThrowsError(try save.change("Take") { _ = try save.take(TestBattle.ITEM, 4) })
      XCTAssertEqual(try TestSave.open(project, "start").bag["goods"]?.first?.count, 3)
      XCTAssertFalse(try save.image().isEmpty)
   }
}
