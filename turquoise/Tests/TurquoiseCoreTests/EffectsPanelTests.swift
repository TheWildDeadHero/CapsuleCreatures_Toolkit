import XCTest
@testable import TurquoiseCore

/// The Effects page.
final class EffectsPanelTests: XCTestCase
{
   private typealias Key = EffectsPanel.Key

   private static let CODE = "move \"Nudge\" {\n   hit {\n      damage;\n      if (user.hp > 10) {\n" +
                             "         heal user 5;\n      }\n   }\n}"
   private static let MOVE = "move:Nudge"

   private var battle: TestBattle!
   private var driver: BattlePanelDriver<EffectsPanel>!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws
   {
      battle = try TestBattle()
      try battle.add_code("move", TestBattle.MOVE, EffectsPanelTests.CODE)
      driver = BattlePanelDriver(project)
   }

   override func tearDown() { (driver, battle) = (nil, nil) }

   private func text(_ owner: String = MOVE) throws -> String { try LogicOwners.text(project, owner) }

   private func row(_ text: String) throws -> String
   {
      let rows = try driver.entries(BlockEditor.Key.ROWS)
      return try XCTUnwrap(rows.first { $0.text.contains(text) }?.id, "no row \(text) in \(rows.map(\.text))")
   }

   private func open() throws { try driver.select(Key.OWNERS, EffectsPanelTests.MOVE) }

   func test_owners_are_grouped_and_filtered() throws
   {
      XCTAssertTrue(try driver.entries(Key.OWNERS).contains { $0.id == EffectsPanelTests.MOVE })
      XCTAssertFalse(try driver.entries(Key.OWNERS).contains { $0.id == "item:Tonic" })

      try driver.view.tick(Key.HAS_LOGIC, false)
      XCTAssertTrue(try driver.entries(Key.OWNERS).contains { $0.id == "item:Tonic" })

      try driver.view.pick(Key.GROUPING, "By source file")
      XCTAssertEqual(try driver.view.list(Key.OWNERS).entries.map(\.text), project.effect_paths + ["(no logic)"])

      try driver.view.pick(Key.USES, "hit")
      XCTAssertEqual(try driver.entries(Key.OWNERS).filter { !$0.id.hasPrefix("group") }.map(\.id),
                     [EffectsPanelTests.MOVE])
      try driver.view.pick(Key.USES, "land")
      XCTAssertEqual(try driver.entries(Key.OWNERS).filter { !$0.id.hasPrefix("group") }.count, 0)
   }

   func test_logic_is_added_given_away_and_removed() throws
   {
      try driver.view.tick(Key.HAS_LOGIC, false)
      try driver.select(Key.OWNERS, "item:Tonic")
      XCTAssertEqual(driver.is_enabled("Remove logic"), false)
      try driver.view.press("Add logic")
      XCTAssertNoThrow(try text("item:Tonic"))

      try project.edit("Item") { _ = try BattleEntries.add(project, "items", "Salve") }
      driver.host.answer(.form { try $0.view().pick("The item that gets Tonic's logic:", "Salve") })
      try driver.view.press("Give to…")
      XCTAssertEqual(driver.page.owner, OwnerKey("item", "Salve"))
      XCTAssertThrowsError(try text("item:Tonic"))

      try driver.view.press("Remove logic")
      XCTAssertThrowsError(try text("item:Salve"))
      XCTAssertEqual(driver.page.document.undo_label, "Remove logic")
   }

   func test_handlers_are_added_moved_and_changed() throws
   {
      try open()
      XCTAssertEqual(try driver.view.list(Key.HANDLERS).entries.map(\.text), ["hit"])
      XCTAssertTrue(driver.labels.contains { $0.hasPrefix("stack ") })

      try driver.view.pick(Key.HOOK, "land")
      try driver.view.press("Add handler")
      XCTAssertEqual(try driver.view.list(Key.HANDLERS).entries.map(\.text), ["hit", "land"])

      try driver.view.press("handler up")
      XCTAssertEqual(try driver.view.list(Key.HANDLERS).entries.map(\.text), ["land", "hit"])
      try driver.view.press("handler down")
      XCTAssertEqual(try driver.view.list(Key.HANDLERS).entries.map(\.text), ["hit", "land"])

      try driver.view.pick(Key.HOOK, "target")
      try driver.view.press("Set hook")
      XCTAssertEqual(try driver.view.list(Key.HANDLERS).entries.map(\.text), ["hit", "target"])

      try driver.view.press("Remove")
      XCTAssertEqual(try driver.view.list(Key.HANDLERS).entries.map(\.text), ["hit"])
   }

   func test_a_handler_can_run_for_each_foe() throws
   {
      try driver.view.tick(Key.HAS_LOGIC, false)
      try driver.select(Key.OWNERS, "item:Tonic")
      try driver.view.press("Add logic")
      try driver.view.pick(Key.HOOK, "on switch_in")
      try driver.view.tick(Key.PER_FOE, true)
      try driver.view.press("Add handler")
      XCTAssertTrue(try text("item:Tonic").contains("per_foe"))
      try driver.view.tick(Key.PER_FOE, false)
      XCTAssertFalse(try text("item:Tonic").contains("per_foe"))
   }

   func test_statements_are_inserted_moved_and_deleted() throws
   {
      try open()
      try driver.select(BlockEditor.Key.ROWS, row("damage"))
      XCTAssertEqual(driver.page.handler, 0)

      let heal = try XCTUnwrap(driver.entries(BlockEditor.Key.PALETTE).first { $0.tip?.hasPrefix("heal") == true })
      try driver.select(BlockEditor.Key.PALETTE, heal.id)
      try driver.view.press("Insert")
      XCTAssertEqual(try text().components(separatedBy: "heal").count, 3)

      // The new statement is picked.
      try driver.view.press("statement up")
      var code = try text()
      XCTAssertLessThan(try XCTUnwrap(code.range(of: "heal")).lowerBound,
                        try XCTUnwrap(code.range(of: "damage")).lowerBound)
      try driver.view.press("statement down")
      try driver.view.press("Delete")
      XCTAssertEqual(try text().components(separatedBy: "heal").count, 2)

      // Dragged into the block of the "if".
      let list = try driver.view.list(BlockEditor.Key.ROWS)
      try XCTUnwrap(list.drop)(row("damage"), row("if"), .on)
      code = try text()
      XCTAssertLessThan(try XCTUnwrap(code.range(of: "heal")).lowerBound,
                        try XCTUnwrap(code.range(of: "damage")).lowerBound)

      try driver.view.list(BlockEditor.Key.PALETTE).activate?(heal.id)
      XCTAssertEqual(try text().components(separatedBy: "heal").count, 3)
   }

   func test_a_statements_fields_are_set() throws
   {
      try open()
      try driver.select(BlockEditor.Key.ROWS, row("heal"))
      let amount = try XCTUnwrap(driver.page.blocks.expression_fields.first).name
      XCTAssertEqual(driver.text("range of \(amount)"), "range 5..5")

      try driver.type(BlockEditor.Key.field(amount), "7")
      XCTAssertTrue(try text().contains("7"))

      // A text that is no expression is refused.
      try driver.type(BlockEditor.Key.field(amount), "7 +")
      XCTAssertEqual(try driver.view.code(BlockEditor.Key.field(amount)).text, "7")
      XCTAssertEqual(driver.host.asked.count, 1)

      let who = try XCTUnwrap(driver.view.all.compactMap(\.label).first { ["who", "target", "subject"].contains($0) })
      try driver.view.enter(who, "target")
      XCTAssertTrue(try text().contains("heal target"))
   }

   func test_reads_and_calls_are_put_into_an_expression() throws
   {
      try open()
      try driver.select(BlockEditor.Key.ROWS, row("heal"))
      let field = BlockEditor.Key.field(try XCTUnwrap(driver.page.blocks.expression_fields.first).name)

      try driver.view.pick(ReadPicker.Label.SUBJECT, "user")
      let stat = try XCTUnwrap(fields(ReadPicker.Label.FIELD).first { $0.hasPrefix("stat ") })
      try driver.view.pick(ReadPicker.Label.FIELD, stat)
      let argument = try XCTUnwrap(LogicNames.lists(project)["stats"]?.last)
      try driver.view.enter(ReadPicker.Label.ARGUMENT, argument)
      XCTAssertTrue(driver.labels.contains("user.stat(\(argument))"))
      try driver.view.press(ReadPicker.Label.INSERT)
      XCTAssertEqual(try driver.view.code(field).insertion?.text, "user.stat(\(argument))")

      let odds = try XCTUnwrap(fields(CallPicker.Label.FUNCTION).first { $0.hasPrefix("odds") })
      try driver.view.pick(CallPicker.Label.FUNCTION, odds)
      try driver.view.enter(CallPicker.Label.COUNT, 3)
      try driver.view.press(CallPicker.Label.INSERT)
      XCTAssertEqual(try driver.view.code(field).insertion?.text.hasPrefix("odds("), true)
   }

   private func fields(_ label: String) -> [String]
   {
      for case .choice(let choice) in driver.view.all.map(\.kind) where choice.label == label
      {
         return choice.options
      }

      return []
   }

   func test_typed_text_and_blocks_follow_each_other() throws
   {
      try open()
      let source = try driver.view.code(Key.SOURCE)
      XCTAssertTrue(source.text.contains("damage;"))
      XCTAssertFalse(source.color(source.text).isEmpty)
      XCTAssertTrue(source.complete("   dama").contains("damage"))
      XCTAssertNotNil(source.help("   ", "hit"))

      source.commit(source.text.replacingOccurrences(of: "heal user 5;", with: "heal user 9;"))
      XCTAssertFalse(try text().contains("9"))
      driver.host.run_waiting()
      XCTAssertNoThrow(try row("heal user 9"))

      // A text that can't be read keeps the last blocks, which can't be changed then.
      source.commit(source.text.replacingOccurrences(of: "damage;", with: "damage"))
      driver.host.run_waiting()
      XCTAssertNoThrow(try row("heal user 9"))
      XCTAssertTrue(driver.shows("Does not parse"))
      XCTAssertEqual(driver.is_enabled("Insert"), false)
      XCTAssertFalse(try driver.view.code(Key.SOURCE).marks.isEmpty)
      XCTAssertFalse(try driver.rows(Key.PROBLEMS).isEmpty)

      try driver.view.press("Go to")
      XCTAssertNotNil(try driver.view.code(Key.SOURCE).target)
      try driver.view.table(Key.PROBLEMS).activate(0)

      driver.page.document.undo()
      XCTAssertFalse(driver.shows("Does not parse"))
   }

   func test_another_page_opens_an_owner_at_a_place() throws
   {
      let path = try XCTUnwrap(project.effect_paths.first)
      XCTAssertTrue(driver.page.pick(EffectsPanel.entry(EffectsPanelTests.MOVE, path, line: 3, column: 7)))
      let target = try XCTUnwrap(driver.view.code(Key.SOURCE).target)
      XCTAssertEqual([target.line, target.column], [3, 7])
      XCTAssertTrue(driver.page.pick("item:Tonic"))
      XCTAssertEqual(driver.page.owner?.name, "Tonic")
      XCTAssertFalse(driver.page.pick("item:Nothing"))
   }
}
