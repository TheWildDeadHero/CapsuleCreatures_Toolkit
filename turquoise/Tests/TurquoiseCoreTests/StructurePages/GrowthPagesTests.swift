import XCTest
@testable import TurquoiseCore

final class ProgressionPanelTests: StructurePageCase
{
   override var id: String { "progression" }

   func test_policies_and_record() throws
   {
      let fields = ["learn.on_full": "No free move slot", "learn.default_moves": "Starting moves",
                    "exp_policy.share": "Shared by", "exp_policy.receivers": "Received by",
                    "exp_policy.outsider": "Outsider bonus"]

      for (key, label) in fields
      {
         let parts = key.split(separator: ".").map(String.init)
         let old = structure.child(parts[0])?.text(parts[1])
         let word = try XCTUnwrap(ProgressionEdits.CHOICES[key]?.first { $0 != old })
         try use { try $0.pick(label, word) }
         XCTAssertEqual(structure.child(parts[0])?.text(parts[1]), word)
      }

      let size = RecordEdits.party_size(project)
      let slots = RecordEdits.move_slots(project)
      try view.enter("Creatures per Rival", size - 1)
      XCTAssertTrue(RecordEdits.party_size(project) == size - 1 || !told.isEmpty)
      try use { try $0.enter("Move slots", slots) }
      XCTAssertEqual(RecordEdits.move_slots(project), slots)
      try view.enter("Move slots", slots + 1)
      XCTAssertTrue(RecordEdits.move_slots(project) == slots + 1 || told.contains("move_slots"), told)
   }

   private var roles: [String] { ProgressionEdits.rows(project).compactMap(\.role) }

   func test_list() throws
   {
      XCTAssertTrue(shows("4/32 entries"))
      let role = try XCTUnwrap(ProgressionEdits.role_choices(project).first { !roles.contains($0) })
      try view.pick("New entry for", role)
      try view.press("Add")
      XCTAssertEqual(roles[1], role, told)
      try view.press("Down")
      XCTAssertEqual(roles[2], role)
      try view.press("Up")
      XCTAssertEqual(roles[1], role)
      try view.press("Remove")
      XCTAssertEqual(roles, ["seed", "stat_genes", "trait", "passive_selector"])
      try view.press("Engine default")
      XCTAssertFalse(structure.has("generation"))
      XCTAssertTrue(shows("engine default (the manifest has no generation list)"))
   }

   func test_ways() throws
   {
      try use { try $0.enter("to", "100") }
      try use { try $0.enter("Random from", "4") }
      XCTAssertEqual(structure.objects("generation")[0].array("random_range")?.integers, [4, 100])
      XCTAssertThrowsError(try view.pick("Draw order", BattleProgression.WIDE_ORDERS.keys[0]))
      try view.enter("to", "max")
      XCTAssertTrue(told.contains("power of two"))
      try use { try $0.enter("Random from", "0") }
      try use { try $0.enter("to", "max") }
      try use { try $0.pick("Draw order", BattleProgression.WIDE_ORDERS.keys[1]) }
      XCTAssertEqual(structure.objects("generation")[0].text("order"), BattleProgression.WIDE_ORDERS.keys[1])
      try use { try $0.pick("Draw order", ProgressionPanel.DEFAULT_ORDER) }

      try view.table("generation").select(2)
      try use { try $0.pick("Fills it with", "constant") }
      try use { try $0.enter("Constant", "3") }
      XCTAssertEqual(structure.objects("generation")[2]["constant"], 3)
      try view.enter("Constant", "many")
      XCTAssertEqual(status, "A constant is a whole number.")
      let role = try XCTUnwrap(ProgressionEdits.role_choices(project).first { !roles.contains($0) })
      try view.pick("Role", role)
      XCTAssertEqual(roles[2], role, told)
   }

   func test_derived() throws
   {
      try view.table("generation").select(2)
      try use { try $0.pick("Fills it with", "derived") }
      let code = try view.code("derived")
      code.commit("seed_lo & 3")
      XCTAssertEqual(code.color("seed_lo & 3").map(\.kind), [.reference, .keyword, .number])
      try use { try $0.press("Apply expression") }
      XCTAssertEqual(structure.objects("generation")[2].text("derived"), "seed_lo & 3")
      try use { try $0.enter("Derived range", "0 3") }
      XCTAssertEqual(structure.objects("generation")[2].array("range")?.integers, [0, 3])
      try view.enter("Derived range", "0")
      XCTAssertTrue(status.contains("two whole numbers"))
      XCTAssertTrue(shows("Reads: "))

      let names = try view.table("inputs").rows.map { $0[0].text }
      let seed = try XCTUnwrap(names.firstIndex(of: "seed_lo"))
      try view.table("inputs").commit(seed, 1, "6")
      try view.pick("Species", "Breezle")
      try view.enter("Element", 0)
      try view.press("Run")
      XCTAssertTrue(shows("= 2"))
      try view.table("inputs").commit(seed, 1, "x")
      XCTAssertEqual(status, "An input is a whole number.")

      // An expression the engine refuses stays in the field.
      try view.code("derived").commit("nowhere + 1")
      try view.press("Apply expression")
      XCTAssertEqual(structure.objects("generation")[2].text("derived"), "seed_lo & 3")
      XCTAssertEqual(try view.code("derived").text, "nowhere + 1")
   }
}

final class TransformationPanelTests: StructurePageCase
{
   override var id: String { "growth_training" }

   private var section: JsonObject { structure.child("transformation")! }
   private var training: JsonObject? { structure.child("training") }

   func test_transformation() throws
   {
      for trigger in TransformationEdits.CANCELLABLE
      {
         let was_on = section.texts("cancel").contains(trigger)
         try use { try $0.tick(trigger, !was_on) }
         XCTAssertEqual(section.texts("cancel").contains(trigger), !was_on)
      }

      try use { try $0.enter("Blocked while", "level < 3") }
      XCTAssertEqual(section.text("blocked"), "level < 3")
      try use { try $0.tick("A transformed creature learns its new species' moves of its level", true) }
      try view.pick("Form role", "(none)")
      XCTAssertTrue(!section.has("form_role") || !told.isEmpty)
      XCTAssertFalse(try view.table("rules").rows.isEmpty)
   }

   func test_contexts() throws
   {
      answer("mood")
      answer("calm, wild")
      try check_one_step { try view.press("Add…") }
      let mood = { try XCTUnwrap(self.section.objects("context_values").last) }
      XCTAssertEqual(try mood().texts("values"), ["calm", "wild"])

      try view.table("context values").commit(1, 3, "wild")
      XCTAssertEqual(try mood()["default"], "wild")
      XCTAssertEqual(try view.table("context values").rows[1][3].text, "wild")

      // The order of the values is asked about.
      try view.table("context values").commit(1, 2, "wild, calm")
      XCTAssertEqual(try mood().texts("values"), ["calm", "wild"])
      host.answer(.yes)
      try view.table("context values").commit(1, 2, "wild, calm")
      XCTAssertEqual(try mood().texts("values"), ["wild", "calm"])
      try view.table("context values").commit(1, 3, "")

      // A value has names or a range: the names go first.
      try view.table("context values").commit(1, 2, "0, 9")
      XCTAssertTrue(told.contains("not both"))

      try view.table("context values").select(1)
      try use { try $0.press("Remove") }
      XCTAssertEqual(section.objects("context_values").count, 1)
   }

   func test_training() throws
   {
      try use { try $0.enter("Most of one stat", 30) }
      try use { try $0.enter("Most in all", 90) }
      XCTAssertEqual(training?["stat_cap"], 30)
      XCTAssertEqual(training?["total_cap"], 90)
      try use { try $0.pick("Gain per foe", "train_gain") }

      if let point = TrainingEdits.points(project).first
      {
         try use { try $0.pick("Gain point", point) }
         try use { try $0.pick("Gain point", "(none)") }
      }

      try use { try $0.table("yields").commit(0, 1, "(none)") }
      XCTAssertEqual(training?.child("yields")?.has("hp"), false)
      try use { try $0.table("yields").commit(0, 1, "yield_hp") }
      XCTAssertEqual(training?.child("yields")?.text("hp"), "yield_hp")
      try check_link { try view.press("Formula…") }

      try use { try $0.tick("Training values", false) }
      XCTAssertNil(training)
      XCTAssertThrowsError(try view.enter("Most in all", 1))

      // The first formula that takes a gain's arguments is tried; here it is the damage's, which the engine refuses.
      try view.tick("Training values", true)
      XCTAssertTrue(training != nil || told.contains("training gain"), told)
   }
}

final class EncounterRulesPanelTests: StructurePageCase
{
   override var id: String { "encounter_rules" }

   func test_every_control() throws
   {
      XCTAssertThrowsError(try view.press("Clear lead rule"))
      try check_one_step { try view.enter("Leads when", "level >= 5") }
      XCTAssertEqual(EncounterRuleEdits.rule(project, .lead), "level >= 5")
      try use { try $0.enter("Hooks' member when", "1") }
      XCTAssertEqual(EncounterRuleEdits.rule(project, .hook_member), "1")
      try use { try $0.press("Clear lead rule") }
      try use { try $0.press("Clear hooks' member rule") }
      XCTAssertNil(EncounterRuleEdits.rule(project, .lead))
      XCTAssertNil(EncounterRuleEdits.rule(project, .hook_member))
      try view.enter("Leads when", "nonsense ==")
      XCTAssertNil(EncounterRuleEdits.rule(project, .lead))

      for party in EncounterRuleEdits.party_names(project)
      {
         try view.pick("Preview with", party)
         XCTAssertTrue(shows("leads"))
      }

      XCTAssertTrue(shows("Pipelines: "))
      let count = try view.table("handlers").rows.count
      answer("night_rule")
      try use { try $0.press("Add global rule…") }
      XCTAssertEqual(try view.table("handlers").rows.count, count + 1)
      try view.table("handlers").select(0)
      try check_link { try view.press("Logic…") }
      try check_link { try view.table("handlers").activate(0) }
   }
}
