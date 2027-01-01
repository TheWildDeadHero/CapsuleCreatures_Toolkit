import XCTest
@testable import TurquoiseCore

/// The Formulas page.
final class RulesPanelTests: XCTestCase
{
   private typealias Key = RulesPanel.Key

   private static let SLOT = "stat_pool"

   private var battle: TestBattle!
   private var driver: BattlePanelDriver<RulesPanel>!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws
   {
      battle = try TestBattle()
      driver = BattlePanelDriver(project)
   }

   override func tearDown() { (driver, battle) = (nil, nil) }

   private var row: Int { RulesetFormulas.slots(project).firstIndex(of: RulesPanelTests.SLOT)! }

   func test_a_formula_is_changed_in_the_table_and_the_field() throws
   {
      let table = try driver.view.table(Key.FORMULAS)
      table.select(row)
      XCTAssertEqual(try driver.view.code(Key.EXPRESSION).text, try driver.rows(Key.FORMULAS)[row][1])

      table.commit(row, 1, "base + level")
      XCTAssertEqual(RulesetFormulas.formula(project, RulesPanelTests.SLOT).text("expr"), "base + level")
      table.commit(row, 2, "2")
      table.commit(row, 3, "700")
      XCTAssertEqual(RulesetFormulas.formula(project, RulesPanelTests.SLOT).array("range")?.items, [2, 700])
      table.commit(row, 3, "many")
      XCTAssertEqual(driver.said, ["Ranges are whole numbers."])

      try driver.type(Key.EXPRESSION, "base * 2")
      XCTAssertEqual(try driver.rows(Key.FORMULAS)[row][1], "base * 2")
      XCTAssertEqual(driver.page.document.undo_label, "Formula")
   }

   func test_unknown_names_and_broken_formulas_are_told() throws
   {
      XCTAssertTrue(driver.page.pick(RulesPanelTests.SLOT))
      XCTAssertFalse(driver.page.pick("nothing"))
      let field = try driver.view.code(Key.EXPRESSION)
      XCTAssertTrue(field.color("base + odd").contains { $0.kind == .problem })
      XCTAssertTrue(field.complete("ba").contains("base"))

      try driver.type(Key.EXPRESSION, "base + odd")
      XCTAssertEqual(try driver.view.table(Key.FORMULAS).rows[row].first?.style, .error)
      XCTAssertTrue(driver.shows("Ruleset: "))
   }

   func test_a_formula_is_tried() throws
   {
      try driver.view.pick(Key.FORMULA, RulesPanelTests.SLOT)
      let inputs = ["base": 40, "gene": 0, "training": 0, "awaken": 0, "level": 1, "trait_pct": 100]

      for input in RulesetFormulas.inputs(project, RulesPanelTests.SLOT)
      {
         try driver.view.enter(input.name, inputs[input.name] ?? 0)
      }
      try driver.view.press("Evaluate")
      XCTAssertEqual(driver.text(Key.RESULT), "= 40")
   }
}
