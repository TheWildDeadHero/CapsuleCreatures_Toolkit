import XCTest
@testable import TurquoiseCore

/// Changes of a battle's structure: stats, stages, the record, the chart, conditions and the turn.
final class BattleStructureTests: XCTestCase
{
   private static let CRIT_RANGE = [0, 4]

   private var battle: TestBattle!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws { battle = try TestBattle() }
   override func tearDown() { battle = nil }

   private func refused(_ change: () throws -> Void) -> String
   {
      do
      {
         try project.edit("Change", change)
         return ""
      }
      catch
      {
         return words(for: error)
      }
   }

   func test_a_renamed_stat_is_followed_by_categories_and_species() throws
   {
      try project.edit("Rename") { _ = try StatEdits.rename(project, "guard", to: "shell") }
      XCTAssertNil(project.problem())
      XCTAssertEqual(CategoryEdits.rows(project).first?.defense, "shell")
   }

   func test_a_stat_a_category_needs_cannot_be_removed()
   {
      XCTAssertFalse(refused { try StatEdits.remove(project, "guard") }.isEmpty)
      XCTAssertEqual(project.stat_names, ["hp", "power", "guard", "speed"])
   }

   func test_older_stages_become_a_list_once() throws
   {
      let structure = project.structure.data
      project.battle.data["stage_names"] = ["critical": "critical hits"]
      structure.child("rules")?["crit_odds"] = [[1, 16], [1, 8]]
      structure.objects("stats")[1]["stage"] = false
      XCTAssertTrue(OlderStructure.needs_migration(project))

      XCTAssertEqual(OlderStructure.migrate(project), ["stages"])
      XCTAssertFalse(OlderStructure.needs_migration(project))

      let rows = StageEdits.rows(project)
      XCTAssertEqual(rows.map(\.name), ["accuracy", "evasion", "critical", "guard", "speed"])
      XCTAssertEqual(rows[2].range, BattleStructureTests.CRIT_RANGE)
      XCTAssertEqual(rows[2].label, "critical hits")
      XCTAssertEqual(rows[2].table, [[1, 16], [1, 8]])
   }

   func test_a_chart_tier_in_use_is_replaced_when_it_goes() throws
   {
      try project.edit("Chart")
      {
         _ = try ChartEdits.add_tier(project, "twice", q8: 512)
         try ChartEdits.set_matchup(project, "Plain", "Plain", "twice")
      }
      XCTAssertEqual(ChartEdits.uses(project, of: "twice"), 1)
      XCTAssertFalse(refused { _ = try ChartEdits.remove_tier(project, "twice") }.isEmpty)
      XCTAssertEqual(refused { _ = try ChartEdits.remove_tier(project, "twice", replacement: "normal") }, "")
      XCTAssertEqual(ChartEdits.tier_names(project), ["normal"])
   }

   func test_the_record_grows_with_a_custom_role() throws
   {
      let before = try XCTUnwrap(RecordEdits.report(project).bytes)
      try project.edit("Role") { _ = try RecordEdits.add_custom_role(project, "mood", width: 32) }
      let after = try RecordEdits.report(project)
      XCTAssertEqual(after.bytes, before + 4)
      XCTAssertEqual(RecordEdits.role_names(project).last, "mood")
   }

   func test_a_status_is_added_renamed_and_removed() throws
   {
      try project.edit("Add") { _ = try ConditionEdits.add(project, "status", "burn") }
      try project.edit("Rename") { _ = try ConditionEdits.rename(project, "status", "burn", to: "chill") }
      XCTAssertEqual(try ConditionEdits.names(project, "status"), ["chill"])
      XCTAssertNil(project.problem())
      try project.edit("Remove") { try ConditionEdits.remove(project, "status", "chill") }
      XCTAssertEqual(try ConditionEdits.names(project, "status"), [])
   }

   func test_a_move_on_the_turns_phases_and_back_writes_the_engines_order() throws
   {
      let before = TurnEdits.phases(project).map(\.run)
      try project.edit("Move") { XCTAssertTrue(try TurnEdits.move_phase(project, 0, to: 1)) }
      XCTAssertNotEqual(TurnEdits.phases(project).map(\.run), before)
      try project.edit("Move") { XCTAssertTrue(try TurnEdits.move_phase(project, 1, to: 0)) }
      XCTAssertEqual(TurnEdits.phases(project).map(\.run), before)
   }

   func test_a_list_with_one_changed_name_is_a_rename()
   {
      XCTAssertEqual(BattleContextEdits.renamed_pair(["cave", "surf"], ["cave", "wade"])?.new, "wade")
      XCTAssertNil(BattleContextEdits.renamed_pair(["cave", "surf"], ["surf", "cave"])?.new)
      XCTAssertNil(BattleContextEdits.renamed_pair(["cave"], ["cave", "surf"])?.new)
   }
}
