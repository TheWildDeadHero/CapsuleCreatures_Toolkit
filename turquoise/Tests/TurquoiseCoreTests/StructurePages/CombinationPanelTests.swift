import XCTest
@testable import TurquoiseCore

final class CombinationPanelTests: StructurePageCase
{
   override var id: String { "combination" }

   private var altar: JsonObject { structure.objects("combine_methods")[0] }

   func test_list() throws
   {
      answer("fuse")
      try check_one_step { try view.press("Add…") }
      XCTAssertEqual(names("combine_methods"), ["merge_altar", "fuse", "grove"])
      try use { try $0.press("Up") }
      try use { try $0.press("Down") }
      answer("melt")
      try use { try $0.press("Rename…") }
      XCTAssertEqual(names("combine_methods"), ["merge_altar", "melt", "grove"])
      try use { try $0.press("Remove") }

      // The nursery names the other method.
      try use { try $0.list("records").select("grove") }
      try view.press("Remove")
      XCTAssertEqual(names("combine_methods"), ["merge_altar", "grove"], told)
   }

   func test_method() throws
   {
      typealias Label = CombinationPanel.MethodLabel
      try check_one_step { try view.enter(Label.LABEL, "Altar") }
      try use { try $0.pick(Label.HELD_ITEMS, CombineEdits.HELD_ITEMS.last!) }
      try use { try $0.pick(Label.AFTERWARDS, "consumed") }
      try use { try $0.pick(Label.AFTERWARDS, "kept") }
      try use { try $0.tick(Label.BOXES, true) }
      try use { try $0.enter(Label.LEVEL, "first.level + 1") }
      try use { try $0.enter(Label.ODDS, "50 if same_species") }
      try use { try $0.enter(Label.FEE, "result.level * 10") }
      XCTAssertEqual([altar.text("label"), altar.text("level")], ["Altar", "first.level + 1"])
      XCTAssertEqual(altar.text("afterwards") ?? CombineEdits.AFTERWARDS[0], "kept", told)
      XCTAssertEqual(altar.child("fee")?.text("value"), "result.level * 10")
      XCTAssertTrue(CombineEdits.takes_from_boxes(altar))

      try use { try $0.enter(Label.MOST, 3) }
      XCTAssertEqual(CombineEdits.count(of: altar).max, 3)
      try use { try $0.enter(Label.FEWEST, 3) }
      XCTAssertEqual(CombineEdits.count(of: altar).min, 3)
      try view.tick(Label.EGGS, true)
      XCTAssertTrue(altar["allow_eggs"].flag == true || !told.isEmpty)
      try view.pick(Label.DELIVERY, CombineEdits.DELIVERIES.last!)
      XCTAssertTrue(altar.text("delivery") == CombineEdits.DELIVERIES.last || !told.isEmpty)
      try view.pick(Label.KIND, CombineEdits.KINDS.last!)
      XCTAssertTrue(altar.text("kind") == CombineEdits.KINDS.last || !told.isEmpty)
   }

   func test_slots() throws
   {
      try view.show_tab("Slots")
      let slot = { (index: Int) in CombineEdits.slots(of: self.altar)[index] }
      let table = CombinationPanel.MethodLabel.SLOTS
      try use { try $0.table(table).commit(1, 1, "other") }
      XCTAssertEqual(slot(1).text("role"), "other")
      try use { try $0.table(table).commit(1, 2, "level >= 8") }
      XCTAssertEqual(slot(1).text("requires"), "level >= 8")
      try use { try $0.table(table).commit(1, 5, "kept") }
      XCTAssertEqual(slot(1).text("afterwards"), "kept")
      try use { try $0.table(table).commit(1, 5, CombinationPanel.AS_METHOD) }
      XCTAssertFalse(slot(1).has("afterwards"))

      // A slot takes an item from the bag instead; then it has a quantity and no requirement. The altar's table needs
      // creatures in both, so another method does.
      answer("brew")
      try use { try $0.press("Add…") }
      let brew = { (index: Int) in CombineEdits.slots(of: self.structure.objects("combine_methods")[1])[index] }
      let item = try XCTUnwrap(project.names_of("items").first)
      try use { try $0.table(table).commit(1, 3, item) }
      XCTAssertTrue(CombineSlotEdits.is_item(brew(1)), told)
      XCTAssertEqual(try view.table(table).rows[1][2].input, .fixed)
      try use { try $0.table(table).commit(1, 4, "3") }
      XCTAssertEqual(brew(1).get("quantity", missing: 1).words, "3", told)
      try use { try $0.table(table).commit(1, 3, "") }
      XCTAssertFalse(CombineSlotEdits.is_item(brew(1)), told)
   }

   func test_tables() throws
   {
      typealias Label = CombinationPanel.TableLabel
      try view.show_tab("Tables")
      let table = { (name: String) in CombineTableEdits.tables(of: self.altar).first { $0.name == name }?.table }
      let values = CombineTableEdits.key_values(project, "type")
      let (fire, water) = (try XCTUnwrap(values.firstIndex(of: "Fire")), try XCTUnwrap(values.firstIndex(of: "Water")))
      XCTAssertEqual(try view.table(Label.CELLS).rows[fire][water + 1].text, "Wind")
      XCTAssertEqual(try view.table(Label.CELLS).rows[water][fire + 1].text, "Wind")
      try use { try $0.table(Label.CELLS).commit(water, fire + 1, "") }
      XCTAssertEqual(try view.table(Label.CELLS).rows[fire][water + 1].text, "")
      try use { try $0.table(Label.CELLS).commit(fire, water + 1, "Light") }
      XCTAssertEqual(try view.table(Label.CELLS).rows[water][fire + 1].text, "Light")
      try use { try $0.tick(Label.SYMMETRIC, false) }
      XCTAssertEqual(try view.table(Label.CELLS).rows[water][fire + 1].text, "")

      try view.press(Label.REMOVE)
      XCTAssertNotNil(table("elements"), "a rule names it")
      answer("kinds")
      try use { try $0.press(Label.ADD) }
      XCTAssertNotNil(table("kinds"), told)
      let keys = SpeciesFieldEdits.fields(project).filter { !$0.values.isEmpty }.map(\.name)

      if let key = keys.first
      {
         try use { try $0.pick(Label.KEY, key) }
         XCTAssertEqual(table("kinds")?.text("key"), key)
      }

      try use { try $0.press(Label.REMOVE) }
      XCTAssertNil(table("kinds"))
      try view.pick(Label.TABLE, "elements")
   }

   func test_rules() throws
   {
      typealias Label = CombinationPanel.RuleLabel
      try view.show_tab("Rules")
      let rules = { CombineRuleEdits.rules(of: self.altar) }
      try use { try $0.enter(Label.WHERE, "cand.base != first.species") }
      XCTAssertEqual(rules()[0].child("pick")?.text("where"), "cand.base != first.species")
      try use { try $0.pick(Label.ELSE, CombineRuleEdits.PICK_ELSE.last!) }
      XCTAssertEqual(rules()[0].child("pick")?.text("else"), CombineRuleEdits.PICK_ELSE.last)
      try view.enter(Label.ORDER, "cand.index")
      try view.pick(Label.PICK, CombineRuleEdits.pick_choices(offers: false).last!)

      answer("Breezle, any")
      let species = project.names_of("species")[0]
      answer_pick("Gives:", species)
      try use { try $0.press(Label.RECIPE) }
      XCTAssertEqual(rules().count, 2, told)
      XCTAssertEqual(rules()[1].text("result"), species)
      try use { try $0.enter(Label.WHEN, "first.level > 9") }
      XCTAssertEqual(rules()[1].text("when"), "first.level > 9")
      XCTAssertThrowsError(try view.enter(Label.OUT_OF, 50))
      try use { try $0.enter(Label.CHANCE, "20") }
      try use { try $0.enter(Label.OUT_OF, 50) }
      XCTAssertEqual(rules()[1].child("chance")?["out_of"], 50)
      XCTAssertThrowsError(try view.enter(Label.WEIGHT, "3"))

      try use { try $0.pick(Label.RESULTS, "random") }
      try use { try $0.enter(Label.WEIGHT, "3") }
      XCTAssertEqual(rules()[1]["weight"].words, "3")
      try use { try $0.press(Label.UP) }
      XCTAssertEqual(rules()[0].text("result"), species)
      try use { try $0.press(Label.DOWN) }

      answer("first.species")
      try use { try $0.press(Label.EXPRESSION) }
      XCTAssertEqual(rules()[2].text("expression"), "first.species", told)
      answer_pick("Table:", "elements")
      try use { try $0.press(Label.TABLE) }
      XCTAssertEqual(rules().count, 4, told)
      try use { try $0.press(Label.REMOVE) }
      try view.list(Label.RULES).select("0")
      try use { try $0.press(Label.REMOVE) }
      XCTAssertEqual(rules().count, 2)
   }

   func test_moves() throws
   {
      typealias Label = CombinationPanel.MoveLabel
      try view.show_tab("Moves")
      let moves = { self.altar.child("moves") ?? JsonObject() }
      try use { try $0.pick(Label.CHOOSER, CombineMoveEdits.CHOOSERS.last!) }
      XCTAssertEqual(moves().text("chooser"), CombineMoveEdits.CHOOSERS.last)
      try use { try $0.enter(Label.LIMIT, 2) }
      XCTAssertEqual(moves()["limit"], 2)
      try use { try $0.tick(Label.FILL, false) }
      XCTAssertEqual(moves()["fill"], false)
      try use { try $0.tick(Label.FILL, true) }
      try view.tick(Label.PUSH, true)
      XCTAssertTrue(moves()["push"].flag == true || !told.isEmpty)

      let known = try XCTUnwrap(CombineMoveEdits.SOURCES.firstIndex(of: "known"))
      let source = { CombineMoveEdits.sources(of: self.altar).first { $0.text("kind") == "known" } }
      try use { try $0.table(Label.SOURCES).commit(known, 2, "3") }
      XCTAssertEqual(source()?["limit"], 3)
      try use { try $0.table(Label.SOURCES).commit(known, 4, "first") }
      XCTAssertEqual(source()?.text("from"), "first")

      // Only what reads every input takes a whole list.
      try view.table(Label.SOURCES).commit(known, 3, DataTable.TICKED)
      XCTAssertTrue(told.contains("whole list"))
      try use { try $0.table(Label.SOURCES).commit(known, 4, CombinationPanel.ANY_INPUT) }
      XCTAssertFalse(source()?.has("from") == true)
      let pairs = try XCTUnwrap(CombineMoveEdits.SOURCES.firstIndex(of: "combine_moves"))
      try use { try $0.table(Label.SOURCES).commit(pairs, 3, DataTable.CLEARED) }
      try use { try $0.table(Label.SOURCES).commit(pairs, 3, DataTable.TICKED) }
      XCTAssertEqual(CombineMoveEdits.sources(of: altar)[0]["all"], true, told)
      try use { try $0.table(Label.SOURCES).commit(known, 1, DataTable.CLEARED) }
      XCTAssertNil(source())
      try use { try $0.table(Label.SOURCES).commit(known, 1, DataTable.TICKED) }
      XCTAssertNotNil(source())
   }

   func test_other_lists() throws
   {
      typealias Label = CombinationPanel.ListLabel
      try view.show_tab("Moves")
      try view.show_tab("Other lists")
      let lists = { CombineListEdits.lists(of: self.altar) }
      let roles = CombineListEdits.role_counts(project).keys
      XCTAssertFalse(roles.isEmpty)
      let role = try XCTUnwrap(roles.first { !CombineListEdits.is_per_stat($0) } ?? roles.first)
      answer_pick("What the creatures store:", role)
      try use { try $0.press(Label.ADD) }
      XCTAssertEqual(lists().first?.text("role"), role, told)
      try use { try $0.pick(Label.CHOOSER, CombineMoveEdits.CHOOSERS[0]) }
      try use { try $0.pick(Label.FROM, "second") }
      XCTAssertEqual(lists().first?.text("from"), "second")
      try use { try $0.pick(Label.FROM, CombinationPanel.ANY_INPUT) }
      try use { try $0.enter(Label.LIMIT, 1) }
      XCTAssertEqual(lists().first?["limit"], 1)
      try use { try $0.tick(Label.FILL, false) }
      XCTAssertEqual(lists().first?["fill"], false)
      try view.enter(Label.AMOUNT, "entry.sum")
      try view.enter(Label.NAMES, CombineListEdits.NAME_WORDS[0])
      XCTAssertTrue(CombineText.names(lists().first?["names"] ?? .null) == CombineListEdits.NAME_WORDS[0]
                    || !told.isEmpty)

      if let other = roles.first(where: { $0 != role })
      {
         answer_pick("What the creatures store:", other)
         try use { try $0.press(Label.ADD) }
         try use { try $0.press(Label.UP) }
         try use { try $0.press(Label.DOWN) }
         try use { try $0.press(Label.REMOVE) }
      }

      try view.list(Label.LISTS).select(role)
      try use { try $0.press(Label.REMOVE) }
      XCTAssertTrue(lists().isEmpty)
      try view.show_tab("Inherited moves")
   }

   func test_messages() throws
   {
      try view.show_tab("Messages")
      let message = try XCTUnwrap(StepEffectEdits.message_choices(project).first)

      for moment in CombineEdits.MOMENTS
      {
         try use { try $0.pick(moment, message) }
         XCTAssertEqual(altar.child("messages")?.text(moment), message)
      }

      try use { try $0.pick(CombineEdits.MOMENTS[0], CombinationPanel.NO_MESSAGE) }
      XCTAssertEqual(altar.child("messages")?.has(CombineEdits.MOMENTS[0]), false)
   }

   func test_preview() throws
   {
      typealias Label = CombinationPanel.PreviewLabel
      XCTAssertTrue(shows("(choose the inputs)"))
      let species = project.names_of("species")
      let element = { (name: String) in
         self.project.battle.data.objects("species").first { $0.text("name") == name }?.texts("types").first
      }
      let fire = try XCTUnwrap(species.first { element($0) == "Fire" })
      let water = try XCTUnwrap(species.first { element($0) == "Water" })
      try view.pick(Label.input(0), fire)
      try view.pick(Label.input(1), water)
      try view.enter(Label.STATE, "nonsense")
      XCTAssertTrue(shows("(no preview: "))
      try view.enter(Label.STATE, "flag.seen=1")
      let refused = outcome
      try view.enter(Label.level(0), 12)
      try view.enter(Label.level(1), 20)
      XCTAssertNotEqual(outcome, refused)
      XCTAssertTrue(outcome.contains("16"), outcome)
      try view.pick(Label.input(1), CombinationPanel.NO_INPUT)
      try view.pick(Label.input(0), CombinationPanel.NO_INPUT)
      XCTAssertTrue(shows("(choose the inputs)"))
      try view.pick(Label.SAVE, CombinationPanel.TYPED_INPUTS)
   }

   func test_preview_of_a_test_save() throws
   {
      let species = project.names_of("species")
      let save = try TestSave.create(project, "start")
      try save.change("Fill")
      {
         _ = try save.put_creature(species[0], level: 12)
         _ = try save.put_creature(species[1], level: 20)
      }
      try view.pick(CombinationPanel.PreviewLabel.SAVE, "start")
      XCTAssertThrowsError(try view.enter(CombinationPanel.PreviewLabel.level(0), 3))

      // The boxed creatures fill the slots in order.
      XCTAssertEqual(choice(CombinationPanel.PreviewLabel.input(0)).flatMap { $0.options[$0.selected ?? 0] },
                     "slot 0: \(species[0]) Lv 12")
      XCTAssertFalse(shows("(choose the inputs)"))
      try view.pick(CombinationPanel.PreviewLabel.input(0), CombinationPanel.NO_INPUT)
      try view.pick(CombinationPanel.PreviewLabel.input(1), CombinationPanel.NO_INPUT)
      XCTAssertTrue(shows("(choose the inputs)"))
   }

   /// What the preview says: the text behind its last field.
   private var outcome: String
   {
      let all = view.all
      let field = all.firstIndex { $0.label == CombinationPanel.PreviewLabel.STATE } ?? 0
      return all[(field + 1)...].first { $0.label != nil }?.label ?? ""
   }
}
