import XCTest
@testable import TurquoiseCore

final class ConditionsPanelTests: StructurePageCase
{
   override var id: String { "conditions" }

   private func label(_ key: String) -> String { ConditionsPanel.label(key) }
   private func label(_ key: String, _ part: String) -> String { ConditionsPanel.label(key, part) }

   func test_status_fields() throws
   {
      let scorch = { try self.record("statuses", "Scorch") }
      try check_one_step { try view.enter(label("residual"), "1/8") }
      XCTAssertEqual(try scorch().text("residual"), "1/8")
      try use { try $0.tick(label("escalating"), true) }
      try use { try $0.enter(label("escalating", "cap"), 7) }
      XCTAssertEqual(try scorch().child("escalating")?["cap"], 7)
      try use { try $0.tick(label("escalating"), false) }
      XCTAssertThrowsError(try view.enter(label("escalating", "cap"), 7))


      // A status that lasts some turns takes them from its holder: it says so.
      try view.enter(label("turns", "most"), 4)
      XCTAssertEqual(try scorch().array("turns")?.integers, [1, 4])
      XCTAssertTrue(shows("skip text"))
      try use { try $0.table("texts").commit(try $0.table("texts").rows.firstIndex { $0[0].text == "skip" }!, 2, "!") }
      try use { try $0.enter(label("turns"), 2) }
      XCTAssertEqual(try scorch().array("turns")?.integers, [2, 4])
      try use { try $0.enter(label("turns"), 6) }
      XCTAssertEqual(try scorch().array("turns")?.integers, [6, 6])
      try use { try $0.list(label("immune_types")).tick?("Water", true) }
      XCTAssertEqual(try Set(scorch().texts("immune_types")), ["Fire", "Water"])
      try use { try $0.enter(label("turns"), 0) }
      XCTAssertEqual(try scorch().array("turns")?.integers ?? [0, 0], [0, 0])
      try use { try $0.tick(label("cured_on_switch"), true) }
      try use { try $0.enter(label("color"), 5) }
      XCTAssertEqual(try scorch()["color"], 5)
      try use { try $0.pick(label("thawed_by_hit"), "Fire") }
      XCTAssertEqual(try scorch().text("thawed_by_hit"), "Fire")
      try use { try $0.pick(label("thawed_by_hit"), "(none)") }
      XCTAssertFalse(try scorch().has("thawed_by_hit"))

      // A refused share stays as it was.
      try view.enter(label("residual"), "much")
      XCTAssertEqual(try scorch().text("residual"), "1/8")
      XCTAssertFalse(told.isEmpty)
   }

   func test_volatile_fields() throws
   {
      try view.show_tab("volatile")
      let flinch = { try self.record("volatiles", "flinch") }
      XCTAssertEqual(try flinch()["skip"], true)
      try view.enter(label("skip"), "always")
      XCTAssertEqual(try flinch()["skip"], true)
      try use { try $0.enter(label("skip"), "1/2") }
      XCTAssertEqual(try flinch().text("skip"), "1/2")

      let range = ConditionFields.RANGE_DURATION
      XCTAssertThrowsError(try view.enter(label("duration", "most"), 3))
      try use { try $0.pick(label("duration"), range) }
      try use { try $0.enter(label("duration", "most"), 3) }
      try use { try $0.enter(label("duration", "fewest"), 2) }
      XCTAssertEqual(try flinch().array("duration")?.integers, [2, 3])
      try use { try $0.pick(label("counts"), ConditionFields.COUNT_MODES.last!) }

      try use { try $0.pick(label("duration"), "until_switch") }

      try use { try $0.tick(label("chain"), true) }
      try use { try $0.enter(label("chain", "one in"), 4) }
      try use { try $0.enter(label("chain", "cap"), 2) }
      XCTAssertEqual(try flinch().child("chain")?["den"], 4)
      XCTAssertEqual(try flinch().child("chain")?["cap"], 2)
      let flag = try XCTUnwrap(FlagEdits.names(project, .move_flags).first)
      try view.pick(label("chain", "kept by"), flag)
      XCTAssertTrue(try flinch().child("chain")?.text("kept_by") == flag || !told.isEmpty)
      try use { try $0.tick(label("chain"), false) }
      XCTAssertFalse(try flinch().has("chain"))

      let event = ConditionFields.CLEAR_EVENTS[0]
      let before = try flinch().array("clears_on")?.texts ?? ConditionFields.CLEAR_EVENTS
      try view.list(label("clears_on")).tick?(event, !before.contains(event))
      XCTAssertTrue(try flinch().texts("clears_on").contains(event) != before.contains(event), told)
   }

   func test_list() throws
   {
      for (kind, list) in [("status", "statuses"), ("volatile", "volatiles"), ("weather", "weathers"),
                           ("side_condition", "side_conditions"), ("field_condition", "field_conditions")]
      {
         try view.show_tab(kind)
         let before = names(list)
         answer("Added")
         try use { try $0.press("New…") }
         XCTAssertEqual(Set(names(list)), Set(before + ["Added"]), told)
         try use { try $0.press("Copy") }
         XCTAssertEqual(names(list).count, before.count + 2, told)
         try use { try $0.press("Up") }
         try use { try $0.press("Down") }
         try use { try $0.press("Delete") }
         try use { try $0.list("records").select("Added") }
         answer("Other")
         try use { try $0.press("Rename…") }
         XCTAssertTrue(names(list).contains("Other"), told)
         try use { try $0.press("Delete") }
         XCTAssertEqual(names(list), before, told)
      }

      // Logic starts the first status: it stays.
      XCTAssertTrue(page.show_page("conditions", entry: "Scorch"))
      try view.press("Delete")
      XCTAssertTrue(names("statuses").contains("Scorch"))
      XCTAssertTrue(told.contains("Scorch"))
      XCTAssertTrue(page.show_page("conditions", entry: "weather:Storm"))
      XCTAssertFalse(page.show_page("conditions", entry: "weather:Scorch"))
      try view.press("Logic…")
   }

   func test_texts() throws
   {
      try view.show_tab("volatile")
      let texts = { try XCTUnwrap(self.record("volatiles", "flinch").child("texts")) }
      try use { try $0.table("texts").commit(0, 1, "text") }
      XCTAssertEqual(try texts()["skip"], "{user}")
      try use { try $0.table("texts").commit(0, 2, "{user} flinched!") }
      XCTAssertEqual(try texts()["skip"], "{user} flinched!")
      XCTAssertEqual(try view.table("texts").rows[0][3].text, "fine")
      try use { try $0.table("texts").commit(0, 1, "message") }
      XCTAssertEqual(try texts().child("skip")?.text("message"), ConditionEdits.messages(project).first)
      try use { try $0.table("texts").commit(0, 2, "staggered") }
      XCTAssertEqual(try texts().child("skip")?.text("message"), "staggered")

      host.answer(.form { try $0.view().enter("Slot:", "start") })
      try use { try $0.press("Add text…") }
      XCTAssertEqual(try texts()["start"], "{user}")
      let row = try XCTUnwrap(view.table("texts").rows.firstIndex { $0[0].text == "start" })
      try view.table("texts").select(row)
      try use { try $0.press("Remove text") }
      XCTAssertFalse(try texts().has("start"))

      // A status has its own slots: none is added, and its texts are typed.
      try view.show_tab("status")
      XCTAssertThrowsError(try view.press("Add text…"))
      try use { try $0.table("texts").commit(0, 2, "{user} burns!") }
      XCTAssertEqual(try record("statuses", "Scorch").child("texts")?["inflicted"], "{user} burns!")
   }

   func test_point_handlers() throws
   {
      let table = PointHandlerTable.Key.TABLE
      let kinds = ConditionEdits.KINDS.filter(ConditionEdits.HANDLER_KINDS.contains)
      XCTAssertFalse(kinds.isEmpty)

      for kind in kinds
      {
         try view.show_tab(kind)

         if try view.list("records").entries.isEmpty
         {
            answer("Added")
            try use { try $0.press("New…") }
         }

         let list = try ConditionEdits.list_key(kind)

         // No point of the ruleset takes this kind: there is nothing to add.
         if try HolderEdits.point_choices(project, list).isEmpty
         {
            XCTAssertThrowsError(try view.press(PointHandlerTable.Key.ADD))
            continue
         }

         let before = try view.table(table).rows.map { $0.map(\.text) }
         try use { try $0.press(PointHandlerTable.Key.ADD) }
         XCTAssertEqual(try view.table(table).rows.count, before.count + 1, "\(kind): \(told)")
         try use { try $0.press(PointHandlerTable.Key.ADD) }
         let codes = { try self.view.table(table).rows.map { $0[1].text } }
         let last = try codes().count - 1
         try use { try $0.table(table).commit(last, 1, "{ modify by 2; }") }
         XCTAssertTrue(try codes()[last].contains("2"), "\(kind): \(told)")
         try view.table(table).select(last)
         let shown = try codes()
         try use { try $0.press(PointHandlerTable.Key.UP) }
         XCTAssertEqual(try codes()[last - 1], shown[last], "\(kind): \(told)")
         try use { try $0.press(PointHandlerTable.Key.DOWN) }
         XCTAssertEqual(try codes(), shown)
         try use { try $0.press(PointHandlerTable.Key.REMOVE) }
         try view.table(table).select(last - 1)
         try use { try $0.press(PointHandlerTable.Key.REMOVE) }
         XCTAssertEqual(try view.table(table).rows.map { $0.map(\.text) }, before, "\(kind): \(told)")
         XCTAssertThrowsError(try view.press(PointHandlerTable.Key.REMOVE))
      }
   }
}

final class TermsPanelTests: StructurePageCase
{
   override var id: String { "terms" }

   private func row(_ concept: String) throws -> Int
   {
      return try XCTUnwrap(view.table("terms").rows.firstIndex { $0[0].text == concept })
   }

   private func term(_ concept: String) -> Json { structure.child("terms")?[concept] ?? .null }

   func test_every_control() throws
   {
      let party = try row("party")
      try check_one_step { try view.table("terms").commit(party, 1, "Trainer") }
      XCTAssertEqual(term("party").object?.text("one"), "Trainer")
      XCTAssertEqual(term("party").object?.text("many"), "Rivals")
      try use { try $0.table("terms").commit(party, 2, "Trainers") }
      XCTAssertEqual(try view.table("terms").rows[party][2].text, "Trainers")
      XCTAssertEqual(term("party").object?.has("many") == true, false)
      try use { try $0.table("terms").commit(party, 1, "Rival") }
      XCTAssertEqual(try view.table("terms").rows[party][2].text, "Rivals")

      try view.table("terms").commit(party, 1, "")
      XCTAssertTrue(status.contains("can't be empty"))

      XCTAssertThrowsError(try view.press("Reset to default"))
      try view.table("terms").pick?([party, try row("trait")])
      try use { try $0.press("Reset to default") }
      XCTAssertTrue(term("party").is_null)
      XCTAssertTrue(term("trait").is_null)
      XCTAssertEqual(try view.table("terms").rows[party][3].text, "engine default")

      let rule = BattleTerms.PLURAL_RULES.last!
      try use { try $0.pick("Plurals left out", rule) }
      XCTAssertEqual(BattleWords.plural_rule(project), rule)
      try use { try $0.pick("Plurals left out", BattleTerms.PLURAL_RULES[0]) }
      XCTAssertNil(BattleWords.plural_rule(project))
   }
}
