import XCTest
@testable import TurquoiseCore

/// The Pipelines & Points page with its damage calculator.
final class PipelinesPanelTests: XCTestCase
{
   private typealias Key = PipelinesPointsPanel.Key
   private typealias Hit = DamageCalculator.Key

   private static let PIPELINE = "combine_odds"

   private var battle: TestBattle!
   private var driver: BattlePanelDriver<PipelinesPointsPanel>!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws
   {
      battle = try TestBattle()
      driver = BattlePanelDriver(project)
   }

   override func tearDown() { (driver, battle) = (nil, nil) }

   // -- steps --------------------------------------------------------------------------------------------------------

   private func steps(_ name: String = PIPELINE) throws -> [String]
   {
      return try PipelineEdits.shown_steps(project, name).map(PipelineEdits.text)
   }

   /// Shows the pipeline with steps of its own: let, roll and a point.
   private func open_changed() throws
   {
      try battle.project.edit_ruleset("Point") { try PipelineEdits.add_point(project, "shift") }
      try driver.view.pick(Key.PIPELINE, PipelinesPanelTests.PIPELINE)
   }

   func test_an_engine_pipeline_is_changed_and_put_back() throws
   {
      try open_changed()
      let before = try steps()
      XCTAssertTrue(driver.shows("the ruleset leaves it out"))
      XCTAssertEqual(driver.is_enabled("Engine default"), false)

      try driver.view.press("Add let")
      XCTAssertEqual(try steps().count, before.count + 1)
      XCTAssertEqual(driver.page.document.undo_label, "Add let step")
      try driver.view.press("Engine default")
      XCTAssertEqual(try steps(), before)
   }

   func test_steps_are_added_moved_and_removed() throws
   {
      try open_changed()
      let count = try steps().count
      try driver.view.press("Add roll")
      try driver.view.press("Add point")
      let added = try steps()
      XCTAssertEqual(added.count, count + 2)
      XCTAssertTrue(added[1].contains("roll"), added[1])
      XCTAssertTrue(added[2].contains("shift"), added[2])

      try driver.view.press("Up")
      XCTAssertEqual(try steps()[1], added[2])
      try driver.view.press("Down")
      XCTAssertEqual(try steps(), added)

      try XCTUnwrap(driver.view.list(Key.STEPS).drop)("2", "0", .above)
      XCTAssertEqual(try steps()[0], added[2])
      XCTAssertEqual(try driver.view.list(Key.STEPS).selected, "0")
      try driver.view.press("Remove")
      XCTAssertEqual(try steps().count, count + 1)

      try driver.select(Key.STEPS, "1")
      XCTAssertEqual(try driver.view.list(Key.STEPS).selected, "1")
   }

   func test_a_steps_parts_are_set() throws
   {
      try open_changed()
      try driver.view.press("Add let")
      try driver.view.enter(Key.VARIABLE, "extra")
      try driver.type(Key.EXPRESSION, "3 * 4")
      XCTAssertTrue(try steps()[1].hasPrefix("let extra"))
      XCTAssertTrue(try steps()[1].contains("3 * 4"))
      XCTAssertTrue(driver.shows("extra is [12, 12] after it"))

      // One end alone is no clamp yet.
      try driver.view.enter(Key.LOWEST, "0")
      XCTAssertNil(try PipelineEdits.shown_steps(project, PipelinesPanelTests.PIPELINE)[1].object?.array("range"))
      try driver.view.enter(Key.HIGHEST, "10")
      let step = try PipelineEdits.shown_steps(project, PipelinesPanelTests.PIPELINE)[1].object
      XCTAssertEqual(step?.array("range")?.items, [0, 10])
      XCTAssertTrue(driver.shows("The clamp can engage"))

      try driver.view.press("Add point")
      try project.edit_ruleset("Point") { try PipelineEdits.add_point(project, "other") }
      try driver.view.pick(Key.POINT, "other")
      XCTAssertTrue(try steps()[2].contains("other"))

      try driver.view.press("Add roll")
      try driver.type(Key.EXPRESSION, "16")
      XCTAssertTrue(try steps()[3].contains("16"))

      try driver.type(Key.EXPRESSION, "16 +")
      XCTAssertTrue(driver.shows("Not analysed: ") || !driver.host.asked.isEmpty)
   }

   // -- points -------------------------------------------------------------------------------------------------------

   func test_points_are_added_changed_and_removed() throws
   {
      try driver.view.show_tab(Key.POINTS)
      driver.host.answer(.text("shift"))
      try driver.view.press("Add point…")
      XCTAssertEqual(driver.page.point, "shift")
      driver.host.answer(.text("other"))
      try driver.view.press("Add point…")

      let row = try XCTUnwrap(driver.rows(Key.POINT_TABLE).firstIndex { $0[0] == "shift" })
      let table = try driver.view.table(Key.POINT_TABLE)
      let holder = try XCTUnwrap(RulesetLanguage.HOLDERS.last)
      table.commit(row, 1, holder)
      table.commit(row, 2, "weather, move ,")
      table.commit(row, 4, "")
      XCTAssertEqual(driver.said, ["A point's range needs both ends."])
      table.commit(row, 3, "1")
      table.commit(row, 4, "90")
      let point = try XCTUnwrap(PipelineEdits.point(project, "shift"))
      XCTAssertEqual(point.text("holder"), holder)
      XCTAssertEqual(point.array("sources")?.texts, ["weather", "move"])
      XCTAssertEqual(point.array("range")?.items, [1, 90])

      table.select(try XCTUnwrap(driver.rows(Key.POINT_TABLE).firstIndex { $0[0] == "other" }))
      XCTAssertNotEqual(driver.page.point, "shift")
      XCTAssertTrue(driver.page.pick("shift"))
      try driver.view.press("Remove point")
      XCTAssertFalse(PipelineEdits.point_names(project).contains("shift"))
   }

   // -- the calculator -----------------------------------------------------------------------------------------------

   private func damage() throws -> Int
   {
      let text = try XCTUnwrap(driver.text(Hit.DAMAGE))
      return try XCTUnwrap(text.split(separator: " ").dropFirst().first.flatMap { Int($0) }, text)
   }

   func test_a_hit_is_worked_out_with_every_choice() throws
   {
      try project.edit("More")
      {
         _ = try ConditionEdits.add(project, "status", "burn")
         _ = try ConditionEdits.add(project, "weather", "rain")
         _ = try ConditionEdits.add(project, "volatile", "dizzy")
         _ = try ConditionEdits.add(project, "side_condition", "wall")
         _ = try BattleEntries.add(project, "passives", "Calm")
         _ = try BattleEntries.add(project, "traits", "Bold")
      }


      // The Blank template's damage is the move's power alone.
      try project.edit_ruleset("Damage") { try PipelineEdits.set_step(project, "damage", 0, "expr", "level") }

      let wisp = DamageTrace.Fighter(TestBattle.SPECIES), ember = DamageTrace.Fighter(TestBattle.OTHER_SPECIES)
      XCTAssertEqual(try damage(), try DamageTrace.hit(project, wisp, ember, TestBattle.MOVE).damage)
      XCTAssertEqual(try driver.rows(Hit.TRACE).last?[3], String(try damage()))

      let (low, high) = (5, 50)
      try driver.view.enter(driver.page.word("level"), low)
      try driver.view.enter(Hit.DEFENDER_LEVEL, high)
      XCTAssertEqual(try damage(), low)
      try driver.view.enter(driver.page.word("level"), high)
      try driver.view.enter(Hit.DEFENDER_LEVEL, low)
      XCTAssertEqual(try damage(), high)

      let concepts = [("weather", "rain"), ("status", "burn"), ("item", TestBattle.ITEM), ("passive", "Calm"),
                      ("trait", "Bold")]

      for (label, name) in concepts.map({ (driver.page.word($0), $1) }) +
         [("Defender \(driver.page.word("trait"))", "Bold"), (Hit.ATTACKER_VOLATILE, "dizzy"),
          (Hit.DEFENDER_VOLATILE, "dizzy"), (Hit.ATTACKER_SIDE, "wall"), (Hit.DEFENDER_SIDE, "wall"),
          (Hit.ATTACKER, TestBattle.OTHER_SPECIES), (Hit.DEFENDER, TestBattle.SPECIES),
          (driver.page.word("move"), TestBattle.MOVE)]
      {
         try driver.view.pick(label, name)
         XCTAssertEqual(driver.chosen(label), name)
         XCTAssertNoThrow(try damage(), label)
      }

      for (label, number) in [(Hit.ROLL, 3), (Hit.HP, 40), (Hit.OFFENSE_STAGE, 1), (Hit.DEFENSE_STAGE, -1),
                              (Hit.ACTIVE, 2)]
      {
         try driver.view.enter(label, number)
         XCTAssertNoThrow(try damage(), label)
      }

      for input in RecordEdits.stat_inputs(project).keys
      {
         try driver.view.enter(driver.page.word(input == "gene" ? "genes" : input), 1)
         XCTAssertNoThrow(try damage(), input)
      }

      try driver.view.tick(Hit.CRITICAL, true)
      try driver.view.tick(Hit.SPREAD, true)
      XCTAssertNoThrow(try damage())
   }
}
