import XCTest
@testable import TurquoiseCore

/// Effect code, formulas, pipelines and expressions.
final class BattleLogicTests: XCTestCase
{
   private static let CODE = "move \"Nudge\" {\n   hit {\n      damage;\n   }\n}"

   private var battle: TestBattle!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws { battle = try TestBattle() }
   override func tearDown() { battle = nil }

   func test_code_is_listed_with_its_handlers() throws
   {
      try battle.add_code("move", TestBattle.MOVE, BattleLogicTests.CODE)
      let handler = try XCTUnwrap(LogicOwners.handlers(project, "move:Nudge").first)
      XCTAssertEqual(handler.name, "hit")
      XCTAssertEqual(handler.statements, 1)
      XCTAssertEqual(LogicCheck.of(project).problems, [])
   }

   func test_a_syntax_error_tells_its_line() throws
   {
      try battle.add_code("move", TestBattle.MOVE, BattleLogicTests.CODE)
      let source = try XCTUnwrap(project.effect_paths.first)
      try project.edit("Type")
      {
         try LogicOwners.set_source_text(project, source, "move \"Nudge\" {\n   hit {\n      damage\n   }\n}\n")
      }
      let problem = try XCTUnwrap(LogicCheck.source_problem(project, source))
      XCTAssertEqual(problem.line, 4)
      XCTAssertTrue(problem.is_error)
   }

   func test_statements_move_in_a_tree() throws
   {
      try battle.add_code("move", TestBattle.MOVE, BattleLogicTests.CODE)
      let tree = try LogicOwners.tree(project, "move:Nudge")
      let body: [Json] = ["handlers", 0, "body"]
      _ = try LogicTree.insert(tree, LogicTree.statement("heal user 5;"), into: body, at: 1)
      XCTAssertTrue(try LogicTree.move(tree, body + [1], by: -1))
      try project.edit("Logic") { try LogicOwners.set_tree(project, "move:Nudge", tree) }

      let text = try LogicOwners.text(project, "move:Nudge")
      let heal = try XCTUnwrap(text.range(of: "heal")), damage = try XCTUnwrap(text.range(of: "damage"))
      XCTAssertLessThan(heal.lowerBound, damage.lowerBound)
   }

   func test_an_expression_is_cut_into_its_pieces()
   {
      let names = ExpressionNames(inputs: ["level"], constants: ["PERCENT"], functions: OrderedMap([("min", 2)]))
      XCTAssertEqual(ExpressionNames.spans("min(level, PERCENT) & odd", names).map(\.kind),
                     [.function, .operator, .input, .operator, .constant, .operator, .bit_operator, .unknown])
      XCTAssertEqual(names.unknown_names("level + odd * odd"), ["odd"])
   }

   func test_a_formula_is_worked_out_and_a_broken_one_told() throws
   {
      let inputs = ["base": 40, "gene": 0, "training": 0, "awaken": 0, "level": 1, "trait_pct": 100]
      XCTAssertEqual(try RulesetFormulas.value(project, "stat_pool", inputs), 40)
      XCTAssertNil(RulesetFormulas.report(project).problem)

      try project.edit_ruleset("Formula") { try RulesetFormulas.set(project, "stat_pool", expr: "base +") }
      XCTAssertNotNil(RulesetFormulas.report(project).problem)
      XCTAssertNotNil(project.problem())
   }

   func test_a_changed_pipeline_goes_back_to_the_engines() throws
   {
      let name = "combine_odds"
      XCTAssertTrue(try PipelineEdits.is_engine_default(project, name))
      let steps = try PipelineEdits.shown_steps(project, name)

      try project.edit_ruleset("Step")
      {
         let step = try PipelineEdits.new_step("let", "odds", "odds")
         _ = try PipelineEdits.add_step(project, name, step)
      }
      XCTAssertFalse(try PipelineEdits.is_engine_default(project, name))
      try project.edit_ruleset("Reset") { XCTAssertTrue(try PipelineEdits.reset(project, name)) }
      XCTAssertEqual(try PipelineEdits.shown_steps(project, name), steps)
   }

   func test_a_step_is_said_in_words() throws
   {
      XCTAssertEqual(try PipelineEdits.kind(of: ["roll": "r", "span": "16"]), "roll")
      XCTAssertEqual(try PipelineEdits.text(of: ["point": "power", "on": "power"]), "point power on power")
      XCTAssertThrowsError(try PipelineEdits.kind(of: ["let": "a", "roll": "b"]))
   }

   func test_a_hit_does_damage() throws
   {
      let (wisp, ember) = (DamageTrace.Fighter(TestBattle.SPECIES), DamageTrace.Fighter(TestBattle.OTHER_SPECIES))
      let trace = try DamageTrace.hit(project, wisp, ember, TestBattle.MOVE)
      XCTAssertGreaterThan(trace.damage, 0)
      XCTAssertNil(trace.decisive)
      XCTAssertEqual(trace.trace.last?.value, trace.damage)
   }
}
