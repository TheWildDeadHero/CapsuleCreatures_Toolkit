import XCTest
@testable import TurquoiseCore

final class NurseryPanelTests: StructurePageCase
{
   override var id: String { "nursery" }

   private var nursery: NurseryEdits.Row?
   {
      return NurseryEdits.names(project).first.flatMap { NurseryEdits.row(project, $0) }
   }

   func test_eggs() throws
   {
      typealias Label = NurseryPanel.EggLabel
      try check_one_step { try view.enter(Label.NAME, "Pod") }
      XCTAssertEqual(EggEdits.row(project)?.name, "Pod")
      try view.enter(Label.SPRITE, "sprite:nothing")
      XCTAssertTrue(EggEdits.row(project)?.sprite == "sprite:nothing" || !told.isEmpty)
      try view.enter(Label.SPRITE, "")

      // Whatever is picked is taken or refused with a reason.
      for (key, label) in Label.CHOICES.entries
      {
         for index in try XCTUnwrap(choice(label), label).options.indices
         {
            let before = structure.copy()
            let shown = try XCTUnwrap(choice(label))
            let asked = host.asked.count
            shown.select(index)

            if structure != before
            {
               let picked = shown.options[index] == NurseryPanel.NONE ? nil : shown.options[index]
               XCTAssertEqual(structure.child("eggs")?.text(key.rawValue), picked, label)
               page.undo()
            }
            else
            {
               XCTAssertTrue(index == shown.selected || host.asked.count > asked, label)
            }
         }
      }

      // The nursery's method makes eggs: they can't go before it.
      try view.tick(Label.HAS_EGGS, false)
      XCTAssertNotNil(EggEdits.row(project))
      XCTAssertFalse(told.isEmpty)
   }

   func test_nursery() throws
   {
      typealias Label = NurseryPanel.NurseryLabel
      try use { try $0.enter(Label.SLOTS, 3) }
      XCTAssertEqual(nursery?.slots, 3, told)
      try use { try $0.enter(Label.ODDS, 200) }
      XCTAssertEqual(nursery?.odds_scale, 200)
      try use { try $0.pick(Label.METHOD, "grove") }
      try use { try $0.pick(Label.CHECK, "grove_check") }

      let (gain, fee) = (nursery?.gain == true, nursery?.fee == true)
      XCTAssertEqual((try? view.enter(Label.EXPERIENCE, "1")) != nil, gain)
      try view.tick(Label.GAINS, true)
      XCTAssertEqual(nursery?.gain, true, told)
      try use { try $0.enter(Label.EXPERIENCE, "held.level / 10 + 1") }
      XCTAssertEqual(nursery?.gain_value, "held.level / 10 + 1", told)
      XCTAssertEqual((try? view.enter(Label.FEE, "1")) != nil, fee)
      try view.tick(Label.COSTS, true)
      try use { try $0.enter(Label.FEE, "100 * levels_gained + 50") }
      XCTAssertTrue(shows("1 levels gained: 150, 5 levels gained: 550, 10 levels gained: 1050"), told)
      try use { try $0.tick(Label.COSTS, false) }
      XCTAssertTrue(shows("is free"))
      try use { try $0.tick(Label.GAINS, false) }
   }

   func test_nurseries() throws
   {
      typealias Label = NurseryPanel.NurseryLabel
      let first = NurseryEdits.names(project)[0]
      try use { try $0.press(Label.ADD) }
      XCTAssertEqual(NurseryEdits.names(project).count, 2, told)
      try use { try $0.enter(Label.NAME, "north") }
      XCTAssertEqual(NurseryEdits.names(project), [first, "north"], told)
      XCTAssertThrowsError(try view.press(Label.DOWN))
      try use { try $0.press(Label.UP) }
      XCTAssertEqual(NurseryEdits.names(project), ["north", first])
      try use { try $0.press(Label.DOWN) }
      try view.pick(Label.NURSERY, "north")
      try use { try $0.press(Label.REMOVE) }
      XCTAssertEqual(NurseryEdits.names(project), [first])
      XCTAssertTrue(page.show_page("nursery", entry: first))

      // A nursery method needs one that runs it.
      try view.tick(Label.HAS_NURSERY, false)
      XCTAssertEqual(NurseryEdits.names(project), [first])
      XCTAssertTrue(told.contains("grove"))
   }

   func test_refusals() throws
   {
      let rows = EggEdits.refusals(project)
      XCTAssertFalse(rows.isEmpty)

      for (index, row) in rows.enumerated()
      {
         try view.table(NurseryPanel.REFUSALS).commit(index, 2, row.takes_eggs ? DataTable.CLEARED : DataTable.TICKED)
         XCTAssertEqual(EggEdits.refusals(project)[index].takes_eggs, !row.takes_eggs, "\(row.label): \(told)")
         page.undo()
      }

      for rule in EggEdits.TRANSFER_RULES
      {
         try view.pick(NurseryPanel.TRANSFER, rule)
         XCTAssertEqual(EggEdits.transfer_rule(project), rule)
      }
   }
}

final class CallsPanelTests: StructurePageCase
{
   override var id: String { "calls" }

   private func key(_ kind: CallEdits.Kind, _ label: String) -> String { CallsPanel.key(kind, label) }

   func test_lists() throws
   {
      XCTAssertThrowsError(try view.press(key(.methods, "Add")))
      try check_one_step { try view.press(key(.lists, "Add")) }
      let first = CallEdits.names(project, .lists)[0]
      let list = { try CallValues.list(self.project, CallEdits.names(self.project, .lists)[0]) }
      try use { try $0.enter(key(.lists, "Label"), "Phone") }
      try use { try $0.enter("Holds", 12) }
      try use { try $0.enter("Accepts", "alike < 2") }
      XCTAssertEqual([try list().label, try list().accepts], ["Phone", "alike < 2"])
      XCTAssertEqual(try list().capacity, 12)

      try use { try $0.press(key(.lists, "Add")) }
      try use { try $0.enter(key(.lists, "Name"), "letters") }
      XCTAssertEqual(CallEdits.names(project, .lists), [first, "letters"], told)
      try use { try $0.press(key(.lists, "Up")) }
      XCTAssertEqual(CallEdits.names(project, .lists), ["letters", first])
      try use { try $0.press(key(.lists, "Down")) }
      try use { try $0.press(key(.lists, "Remove")) }
      XCTAssertEqual(CallEdits.names(project, .lists), [first])

      let script = CallEdits.script_choices(project).first

      for label in ["A call rings", "A contact arrived", "A contact was lost"]
      {
         try view.pick(label, script ?? CallsPanel.NONE)
         try view.pick(label, CallsPanel.NONE)
      }
   }

   func test_methods() throws
   {
      typealias Label = CallsPanel.MethodLabel
      try view.press(key(.lists, "Add"))
      try use { try $0.press(key(.methods, "Add")) }
      let name = CallEdits.names(project, .methods)[0]
      let method = { try CallValues.method(self.project, name) }

      try use { try $0.enter(key(.methods, "Label"), "Ring") }
      try use { try $0.enter(key(.methods, "Condition"), "callee.level >= 10") }
      XCTAssertThrowsError(try view.enter("Odds out of", 50))
      try use { try $0.enter(key(.methods, "Odds"), "50 + calls") }
      try use { try $0.enter("Odds out of", 200) }
      try use { try $0.enter(key(.methods, "Fee"), "callee.level * 10") }
      try use { try $0.enter(key(.methods, "Rest (steps)"), "100") }
      XCTAssertEqual([try method().label, try method().requires, try method().odds, try method().fee,
                      try method().rest],
                     ["Ring", "callee.level >= 10", "50 + calls", "callee.level * 10", "100"])
      XCTAssertEqual(try method().out_of, 200)

      XCTAssertThrowsError(try view.enter(key(.methods, "Arrival odds"), "90"))
      try use { try $0.tick(Label.ARRIVES, true) }
      try use { try $0.enter(key(.methods, "Arrives after (steps)"), "200") }
      try use { try $0.enter(key(.methods, "Arrival odds"), "90") }
      try use { try $0.enter("Arrival odds out of", 110) }
      XCTAssertEqual(try method().arrive_out_of, 110)
      try view.pick("List called", CallEdits.names(project, .lists)[0])

      // What a call changes.
      let role = try XCTUnwrap(CallEdits.role_choices(project).first)
      try view.pick(Label.ROLE, role)
      try view.pick(Label.MOMENT, CallEdits.MOMENTS[0])
      try view.enter(Label.VALUE, "callee.level + 1")
      try use { try $0.press(Label.ADD) }
      XCTAssertEqual(try CallValues.changes(project, name).map(\.role), [role], told)
      try use { try $0.table(Label.CHANGES).commit(0, 2, "callee.level + 2") }
      XCTAssertEqual(try CallValues.changes(project, name)[0].value, "callee.level + 2", told)
      try view.table(Label.CHANGES).select(0)
      try use { try $0.press(Label.REMOVE) }
      XCTAssertEqual(try CallValues.changes(project, name).count, 0)

      // The preview: a contact below level 10 does not answer.
      try view.pick(Label.SPECIES, project.names_of("species")[1])
      let before = view.all.compactMap(\.label)
      try view.enter(Label.LEVEL, 2)
      XCTAssertNotEqual(view.all.compactMap(\.label), before)

      // A call from the contact is checked by a step effect.
      XCTAssertThrowsError(try view.pick("Check (step effect)", "bond"))
      try view.enter(key(.methods, "Fee"), "")
      try view.pick("Direction", CallEdits.INCOMING)
      XCTAssertEqual(try method().direction, CallEdits.INCOMING, told)
      let steps = CallEdits.step_choices(project)
      try steps.forEach { try view.pick("Check (step effect)", $0) }
   }

   func test_method_list() throws
   {
      try view.press(key(.lists, "Add"))
      try use { try $0.press(key(.methods, "Add")) }
      try use { try $0.press(key(.methods, "Add")) }
      try use { try $0.enter(key(.methods, "Name"), "whistle") }
      XCTAssertEqual(CallEdits.names(project, .methods).last, "whistle", told)
      try use { try $0.press(key(.methods, "Up")) }
      XCTAssertEqual(CallEdits.names(project, .methods).first, "whistle")
      try use { try $0.press(key(.methods, "Down")) }
      try view.pick("Call method", CallEdits.names(project, .methods)[0])
      XCTAssertTrue(page.show_page("calls", entry: "whistle"))

      // A method calls the list: it stays until the methods are gone.
      try view.press(key(.lists, "Remove"))
      XCTAssertEqual(CallEdits.names(project, .lists).count, 1)
      try use { try $0.press(key(.methods, "Remove")) }
      try use { try $0.press(key(.methods, "Remove")) }
      try use { try $0.press(key(.lists, "Remove")) }
      XCTAssertTrue(CallEdits.names(project, .lists).isEmpty)
   }
}
