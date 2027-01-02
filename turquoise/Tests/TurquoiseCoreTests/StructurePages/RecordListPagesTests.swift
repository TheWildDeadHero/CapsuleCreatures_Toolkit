import XCTest
@testable import TurquoiseCore

final class DelayedHitsPanelTests: StructurePageCase
{
   override var id: String { "delayed_hits" }

   func test_every_control() throws
   {
      XCTAssertTrue(shows("No delayed hit yet"))
      answer("echo")
      try check_one_step { try view.press("Add…") }
      answer("later")
      try use { try $0.press("Add…") }
      XCTAssertEqual(names("delayed_hits"), ["echo", "later"])

      try use { try $0.press("Up") }
      XCTAssertEqual(names("delayed_hits"), ["later", "echo"])
      try use { try $0.press("Down") }
      try use { try $0.list("records").select("echo") }

      // Without a list of its own a hit takes everything.
      let word = DelayedHitEdits.AT_USE[0]
      try use { try $0.list("Taken on use").tick?(word, false) }
      XCTAssertEqual(try record("delayed_hits", "echo").texts("at_use"), Array(DelayedHitEdits.AT_USE.dropFirst()))
      try use { try $0.list("Taken on use").tick?(word, true) }
      XCTAssertFalse(try record("delayed_hits", "echo").has("at_use"))

      for flag in DelayedHitEdits.FLAGS
      {
         let old = try XCTUnwrap(DelayedHitEdits.rows(project).first?.flags[flag])
         try use { try $0.tick(flag, !old) }
         XCTAssertEqual(try DelayedHitEdits.rows(project).first?.flags[flag], !old)
      }

      XCTAssertTrue(shows("no check"))
      try use { try $0.enter("Accuracy when it lands", 80) }
      XCTAssertEqual(try DelayedHitEdits.rows(project).first?.accuracy, 80)
      let message = try XCTUnwrap(DelayedHitEdits.message_choices(project).last)
      try use { try $0.pick("A miss says", message) }
      XCTAssertEqual(try DelayedHitEdits.rows(project).first?.miss_message, message)
      XCTAssertTrue(shows("echo is used by: nothing"))

      answer("boom")
      try use { try $0.press("Rename…") }
      XCTAssertEqual(names("delayed_hits"), ["boom", "later"])
      try use { try $0.press("Remove") }
      XCTAssertEqual(names("delayed_hits"), ["later"])
   }
}

final class FieldEffectsPanelTests: StructurePageCase
{
   override var id: String { "field_effects" }

   func test_every_control() throws
   {
      answer("glow")
      try check_one_step { try view.press("Add…") }
      XCTAssertEqual(names("field_effects"), ["ward", "glow"])
      try use { try $0.enter("Label", "Glow") }
      try use { try $0.pick("Counts", "minutes") }
      try use { try $0.pick("Started again", FieldEffectEdits.STACKS.last!) }
      try use { try $0.enter("When it ends", "The glow fades.") }
      try use { try $0.tick("Survives a save (off: a loaded save starts without it)", false) }
      let row = try XCTUnwrap(FieldEffectEdits.rows(project).last)
      XCTAssertEqual([row.label, row.unit, row.stack, row.expiry],
                     ["Glow", "minutes", FieldEffectEdits.STACKS.last!, "The glow fades."])
      XCTAssertFalse(row.persists)
      XCTAssertTrue(shows("Script names: variable \(row.var)"))

      try use { try $0.press("Up") }
      XCTAssertEqual(names("field_effects"), ["glow", "ward"])
      try use { try $0.press("Down") }
      answer("shine")
      try use { try $0.press("Rename…") }
      try use { try $0.press("Remove") }
      XCTAssertEqual(names("field_effects"), ["ward"])

      // Effect logic starts the ward: it can't be removed.
      try use { try $0.press("Remove") }
      XCTAssertEqual(names("field_effects"), ["ward"])
      XCTAssertTrue(told.contains("ward"))
   }

   func test_pick_from_elsewhere()
   {
      XCTAssertTrue(page.show_page("step_effects", entry: "bond"))
      XCTAssertFalse(page.show_page("step_effects", entry: "nothing"))
   }
}

final class StepEffectsPanelTests: StructurePageCase
{
   override var id: String { "step_effects" }

   func test_every_control() throws
   {
      answer("hunger")
      try check_one_step { try view.press("Add…") }
      XCTAssertEqual(names("step_effects"), ["blight", "hunger", "bond", "grove_check", "egg_cycle"])
      try use { try $0.enter("Label", "Hunger") }
      try use { try $0.enter("Runs every (steps)", 32) }
      try use { try $0.pick("At 0 hit points", StepEffectEdits.DAMAGE_RULES.last!) }

      let message = try XCTUnwrap(StepEffectEdits.message_choices(project).last)

      for moment in StepEffectEdits.MOMENTS
      {
         try use { try $0.pick("Message: \(moment)", message) }
         XCTAssertEqual(try record("step_effects", "hunger").child("messages")?.text(moment), message)
         try use { try $0.pick("Message: \(moment)", "(none)") }
      }

      try use { try $0.pick("Script after a run", "(none)") }
      let row = try XCTUnwrap(StepEffectEdits.rows(project)[1])
      XCTAssertEqual([row.label, row.damage], ["Hunger", StepEffectEdits.DAMAGE_RULES.last!])
      XCTAssertEqual(row.every, 32)
      XCTAssertTrue(shows("(0 to 31)"))

      try use { try $0.press("Up") }
      try use { try $0.press("Down") }
      answer("thirst")
      try use { try $0.press("Rename…") }
      try use { try $0.press("Remove") }
      XCTAssertEqual(names("step_effects"), ["blight", "bond", "grove_check", "egg_cycle"])
   }

   func test_logic() throws
   {
      let table = try view.table(StepEffectsPanel.HANDLERS)
      XCTAssertFalse(table.rows.isEmpty)
      XCTAssertThrowsError(try view.press("Logic…"))
      table.select(0)
      try view.press("Logic…")
      table.activate(0)
   }
}

final class FieldActionsPanelTests: StructurePageCase
{
   override var id: String { "field_actions" }

   private func row() throws -> FieldActionEdits.Row
   {
      return try XCTUnwrap(FieldActionEdits.rows(project).first)
   }

   func test_fields() throws
   {
      try check_one_step { try view.enter("Label", "Cross") }
      try use { try $0.tick("Asks first (yes / no), then runs the script", false) }
      XCTAssertThrowsError(try view.enter("Question", "x"))
      try use { try $0.tick("Asks first (yes / no), then runs the script", true) }
      try use { try $0.enter("Question", "Wade?\\nNow?") }
      try use { try $0.tick("Eggs may use it", true) }
      try use { try $0.enter("Runs", "wade_now") }
      XCTAssertEqual([try row().label, try row().prompt, try row().script], ["Cross", "Wade?\nNow?", "wade_now"])
      XCTAssertEqual(try record("field_actions", "wade")["allow_eggs"], true)
   }

   func test_requirement() throws
   {
      let code = try view.code("requires")
      code.commit("nonsense ==")
      try view.press("Check")
      XCTAssertFalse(shows("The engine takes it."))
      try view.press("Apply")
      XCTAssertEqual(try row().requires, "knows.tide_slam || knows.torrent")

      code.commit("level >= 5")
      XCTAssertEqual(try view.code("requires").text, "level >= 5")
      try view.press("Check")
      XCTAssertTrue(shows("The engine takes it."))
      XCTAssertEqual(try row().requires, "knows.tide_slam || knows.torrent")
      try use { try $0.press("Apply") }
      XCTAssertEqual(try row().requires, "level >= 5")
      XCTAssertTrue(try view.code("requires").complete("lev").contains("level"))
   }

   func test_target() throws
   {
      try use { try $0.enter("Named", "lava") }
      XCTAssertEqual([try row().target, try row().target_name], ["behavior", "lava"])

      // A kind of which the game has no names waits for one: no action names a tag any more.
      try use { try $0.list("records").select("light") }
      try use { try $0.press("Remove") }
      try use { try $0.list("records").select("wade") }
      let kind = try XCTUnwrap(FieldActionEdits.TARGETS.first
      {
         $0 != FieldActionEdits.MENU_TARGET && FieldActionEdits.target_choices(project, $0).isEmpty
      })
      try view.pick("Used on", kind)
      XCTAssertEqual(try row().target, "behavior")
      try use { try $0.enter("Named", "stone") }
      XCTAssertEqual([try row().target, try row().target_name], [kind, "stone"])
      try use { try $0.pick("Used on", FieldActionEdits.MENU_TARGET) }
      XCTAssertEqual(try row().target, FieldActionEdits.MENU_TARGET)
      XCTAssertThrowsError(try view.enter("Named", "x"))
   }

   func test_list_and_preview() throws
   {
      answer("dive")
      host.answer(.form { try $0.view().enter("Script it runs:", "field_dive") })
      try use { try $0.press("Add…") }
      XCTAssertEqual(names("field_actions"), ["wade", "dive", "clear", "light"])
      try use { try $0.press("Up") }
      try use { try $0.press("Down") }
      answer("sink")
      try use { try $0.press("Rename…") }
      try use { try $0.press("Remove") }
      XCTAssertEqual(names("field_actions"), ["wade", "clear", "light"])

      for party in EncounterRuleEdits.party_names(project)
      {
         try view.pick("Party", party)
         XCTAssertTrue(shows("wade: "))
      }
   }
}
