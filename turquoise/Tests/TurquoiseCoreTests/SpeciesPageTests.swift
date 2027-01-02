import XCTest
@testable import TurquoiseCore

/// The Species page: every control once, and what it changes.
final class SpeciesPageTests: XCTestCase
{
   private typealias Control = SpeciesPanel.Control
   private typealias Tab = SpeciesGrowthTabs.Key

   /// A battle with two types a species, a passive slot, fields, training and eggs.
   private func page() throws -> ContentPageDriver<SpeciesPanel>
   {
      return try ContentPageDriver { project in
         try RulesetFormulas.set(project, "stat_other", expr: "base + level + gene")
         _ = try BattleEntries.add(project, "types", "Fire")
         _ = try BattleEntries.add(project, "passives", "Calm")
         _ = try BattleEntries.add(project, "moves", "Shove")
         _ = try BattleEntries.add(project, "items", "Stone")
         try ChartEdits.set_option(project, "types_per_species", 2)
         _ = try SpeciesFieldEdits.add(project, "weight", width: 8, default: 3)
         _ = try SpeciesFieldEdits.add(project, "family", width: 2)
         _ = try SpeciesFieldEdits.set_values(project, "family", ["field", "water"])
      }
   }

   func test_the_list_and_its_buttons() throws
   {
      let use = try page()
      XCTAssertEqual(try use.view.list(EntryPanel.Key.ENTRIES).selected, TestBattle.SPECIES)
      try use.view.list(EntryPanel.Key.ENTRIES).select(TestBattle.OTHER_SPECIES)
      XCTAssertEqual(use.page.picked, TestBattle.OTHER_SPECIES)

      use.host.answer(.text("Ash"))
      try use.expect("New Species") { try use.view.press("New…") }
      XCTAssertEqual(use.page.picked, "Ash")
      try use.expect("Copy Species") { try use.view.press("Copy") }

      use.host.answer(.text("Cinder"))
      use.host.answer(.yes)
      try use.expect("Rename") { try use.view.press("Rename…") }
      XCTAssertEqual(use.project.names_of("species"), [TestBattle.SPECIES, TestBattle.OTHER_SPECIES, "Ash", "Cinder"])
      try use.expect("Move") { try use.view.press("Up") }
      try use.expect("Move") { try use.view.press("Down") }
      try use.expect("Delete Species") { try use.view.press("Delete") }
   }

   func test_every_value_of_a_species() throws
   {
      let use = try page()
      let entry = { try use.entry("species", TestBattle.SPECIES) }
      try use.expect("Set types") { try use.view.pick(Control.type(0), "Fire") }
      try use.expect("Set types") { try use.view.pick(Control.type(1), "Plain") }
      XCTAssertEqual(try entry().texts("types"), ["Fire", "Plain"])
      try use.expect("Set types") { try use.view.pick(Control.type(1), NameChoice.NONE) }
      XCTAssertEqual(try entry().texts("types"), ["Fire"])

      try use.expect("Set base stats") { try use.view.enter(Control.base("Power"), 77) }
      XCTAssertEqual(try entry().array("base")?.integers[1], 77)

      let slot = PassiveSlotEdits.names(use.project)[0]
      try use.expect("Set Passives") { try use.view.pick(Control.passive(slot), "Calm") }
      XCTAssertEqual(try entry().texts("passives"), ["Calm"])
      try use.expect("Set Passives") { try use.view.pick(Control.passive(slot), NameChoice.NONE) }
      XCTAssertEqual(try entry().array("passives")?.count, 0)

      try use.expect("Set species field") { try use.view.enter(Control.field("weight"), 9) }
      try use.expect("Set species field") { try use.view.pick(Control.field("family"), "water") }
      XCTAssertEqual(use.value(Control.field("family")), "water")
      try use.expect_nothing { try use.view.enter(Control.field("weight"), 9) }

      try use.expect("Set exp_yield") { try use.view.enter(Control.EXP_YIELD, 12) }
      try use.expect("Set front") { try use.view.enter("Front sprite", " wisp_front ") }
      XCTAssertEqual(try entry().text("front"), "wisp_front")
      try use.expect("Set back") { try use.view.enter("Back sprite", "wisp_back") }
      try use.expect("Set back") { try use.view.enter("Back sprite", "") }
      XCTAssertFalse(try entry().has("back"))
   }

   func test_the_growth_choice() throws
   {
      let use = try page()
      try use.project.edit("Growth") { use.project.structure.data.child("growth")?["slow"] = "n*n*2" }
      try use.expect("Set growth") { try use.view.pick("Growth", "slow") }
      XCTAssertEqual(try use.entry("species", TestBattle.SPECIES).text("growth"), "slow")
   }

   func test_the_learnset_and_what_can_be_taught() throws
   {
      let use = try page()
      let entry = { try use.entry("species", TestBattle.SPECIES) }
      try use.view.enter("Level", 7)
      try use.view.pick("Move", "Shove")
      try use.expect("Learn move") { try use.view.press(Control.LEARN) }
      XCTAssertEqual(try use.view.table(Control.LEARNSET).rows.map { $0.map(\.text) }, [["1", "Nudge"], ["7", "Shove"]])

      try use.expect("Teachable") { try use.view.press("Add move") }
      XCTAssertEqual(try entry().texts("teachable"), ["Shove"])
      try use.expect("Teachable") { try use.view.press("Remove move") }

      XCTAssertFalse(use.is_enabled(Control.FORGET))
      try use.view.table(Control.LEARNSET).pick?([0])
      try use.expect("Remove learnset rows") { try use.view.press(Control.FORGET) }
      XCTAssertEqual(try use.view.table(Control.LEARNSET).rows.count, 1)
      XCTAssertFalse(use.is_enabled(Control.FORGET))
   }

   func test_the_items_an_unowned_creature_holds() throws
   {
      let use = try page()
      XCTAssertTrue(use.shows("holds nothing"))
      try use.expect_nothing { try use.view.press(Control.UNOWNED_SET) }
      XCTAssertTrue(use.said.last?.contains("chance") == true)

      try use.view.enter("Chance", "5%")
      try use.expect("Unowned held item") { try use.view.press(Control.UNOWNED_SET) }
      try use.view.pick(Control.UNOWNED_ITEM, "Stone")
      try use.view.enter("Chance", "1/20")
      try use.expect("Unowned held item") { try use.view.press(Control.UNOWNED_SET) }
      XCTAssertTrue(use.shows("Stone"))
      try use.expect("Move unowned held item") { try use.view.press(Control.UNOWNED_UP) }
      try use.expect("Move unowned held item") { try use.view.press(Control.UNOWNED_DOWN) }
      try use.expect("Remove unowned held item") { try use.view.press(Control.UNOWNED_REMOVE) }
      XCTAssertEqual(try UnownedItemEdits.items(use.project, of: TestBattle.SPECIES).count, 1)
   }

   func test_the_stat_preview_follows_its_level() throws
   {
      let use = try page()
      let stats = { use.texts.first { $0.contains("Power ") } }
      let highest = stats()
      XCTAssertNotNil(highest, "\(use.texts)")
      try use.view.enter(Control.input("level"), 1)
      XCTAssertNotEqual(stats(), highest)
   }

   func test_the_preview_has_an_input_for_each_role_the_record_holds() throws
   {
      let use = try page()
      try use.project.edit("Roles") { _ = try RecordEdits.add_engine_role(use.project, "stat_genes") }
      let before = use.texts.first { $0.contains("Power ") }
      try use.view.enter(Control.input("gene"), 9)
      XCTAssertNotEqual(use.texts.first { $0.contains("Power ") }, before)
   }

   func test_an_egg_of_the_species() throws
   {
      let use = try page()
      XCTAssertTrue(use.shows("no eggs (Structure > Nursery)"))

      try use.project.edit("Eggs")
      {
         _ = try RecordEdits.add_custom_role(use.project, "egg", width: 1)
         _ = try RecordEdits.add_custom_role(use.project, "hatch_counter", width: 8)
         _ = try SpeciesFieldEdits.add(use.project, "hatch_cycles", width: 6, default: 5)
         _ = try SpeciesFieldEdits.add(use.project, "egg_look", width: 2)
         try StepEffectEdits.add(use.project, "egg_cycle", every: 8)
         try EggEdits.enable(use.project, try EggEdits.defaults(use.project))
      }
      XCTAssertEqual(use.value("hatch cycles"), "5")
      XCTAssertFalse(use.is_enabled("egg look"))
      XCTAssertTrue(use.shows("every egg shows the game's own egg drawing"))

      try use.expect("Set species field") { try use.view.enter("hatch cycles", 11) }
      try use.project.edit("Look") { try EggEdits.set(use.project, .sprite_field, "egg_look") }
      try use.expect("Set species field") { try use.view.enter("egg look", 2) }
      let own = try use.entry("species", TestBattle.SPECIES).child("fields")
      XCTAssertEqual(own?.integer("hatch_cycles"), 11)
      XCTAssertEqual(own?.integer("egg_look"), 2)
   }

   // -- the tabs ------------------------------------------------------------------------------------------------------

   func test_transformation_rules() throws
   {
      let use = try page()
      try use.project.edit("Role") { _ = try RecordEdits.add_engine_role(use.project, "held_item") }
      try use.view.pick(Tab.rule("into"), TestBattle.OTHER_SPECIES)
      try use.view.enter(Tab.rule("when"), "level >= 16")
      try use.view.tick(Tab.rule("level_up"), true)
      try use.expect("Add transformation") { try use.view.press(Tab.rule("add")) }
      XCTAssertEqual(try use.view.table(Tab.RULES).rows[0].map(\.text)[1...3],
                     [TestBattle.OTHER_SPECIES, "level >= 16", "level_up"])

      try use.view.enter(Tab.rule("when"), "level >= 30 && held_item == stone")
      try use.view.tick(Tab.rule("level_up"), false)
      try use.view.tick(Tab.rule("takes_item"), true)
      try use.view.pick(Tab.rule("also"), TestBattle.SPECIES)
      try use.expect("Add transformation") { try use.view.press(Tab.rule("add")) }

      try use.view.table(Tab.RULES).select(0)
      XCTAssertEqual(use.value(Tab.rule("when")), "level >= 16")
      XCTAssertEqual(use.value(Tab.rule("level_up")), "on")
      try use.view.enter(Tab.rule("when"), "level >= 17")
      try use.expect("Set transformation") { try use.view.press(Tab.rule("apply")) }
      XCTAssertEqual(try GrowthEdits.rows(use.project, TestBattle.SPECIES)[0].when, "level >= 17")

      try use.expect("Move transformation") { try use.view.press(Tab.rule("down")) }
      try use.expect("Move transformation") { try use.view.press(Tab.rule("up")) }

      // The preview finds the rule that holds.
      try use.view.pick("Preview: on", "level_up")
      XCTAssertTrue(use.shows("does not hold"), "\(use.texts)")
      try use.view.enter(Tab.PREVIEW_LEVEL, 20)
      XCTAssertTrue(use.shows("level >= 17 holds"), "\(use.texts)")
      try use.view.enter("Roles", "friendship")
      XCTAssertTrue(use.shows("roles: ROLE=NUMBER"))
      try use.view.enter("Roles", "level=3")
      XCTAssertTrue(use.shows("level >= 17 does not hold"))
      try use.view.pick(Tab.PREVIEW_ITEM, "Stone")

      try use.expect("Remove transformation") { try use.view.press(Tab.rule("remove")) }
      XCTAssertEqual(try GrowthEdits.rows(use.project, TestBattle.SPECIES).count, 1)
   }

   func test_the_preview_reads_the_contexts() throws
   {
      let use = try page()
      try use.project.edit("Contexts")
      {
         _ = try TransformationEdits.add_context(use.project, "place", values: ["cave", "shore"])
         _ = try TransformationEdits.add_context(use.project, "luck", range: [0, 9])
         _ = try GrowthEdits.add(use.project, TestBattle.SPECIES, into: TestBattle.OTHER_SPECIES,
                                 when: "place == shore && luck > 4")
      }
      XCTAssertTrue(use.shows("does not hold"), "\(use.texts)")
      try use.view.pick(Tab.context("place"), "shore")
      try use.view.enter(Tab.context("luck"), 5)
      XCTAssertFalse(use.shows("does not hold"), "\(use.texts)")
   }

   func test_forms() throws
   {
      let use = try page()
      try use.view.show_tab("forms")
      try use.project.edit("Role")
      {
         _ = try RecordEdits.add_custom_role(use.project, "form", width: 4)
         try TransformationEdits.set(use.project, "form_role", "form")
      }

      try use.view.enter(Tab.form("name"), "tall")
      try use.view.enter(Tab.form("types"), "Fire")
      try use.view.enter(Tab.form("base"), "1, two")
      try use.expect_nothing { try use.view.press(Tab.form("add")) }
      XCTAssertTrue(use.host.asked.last?.contains("whole numbers") == true)
      try use.view.enter(Tab.form("base"), "9,9,9,9")
      try use.view.enter(Tab.form("front"), "sprite:Tall")
      try use.expect("Add form") { try use.view.press(Tab.form("add")) }
      XCTAssertEqual(try use.view.table(Tab.FORMS).rows.last?.map(\.text)[1...2], ["tall", "types,base,front"])

      try use.view.table(Tab.FORMS).select(try use.view.table(Tab.FORMS).rows.count - 1)
      XCTAssertEqual(use.value(Tab.form("base")), "9,9,9,9")
      XCTAssertTrue(use.shows("Effect logic naming it: none"))
      try use.view.enter(Tab.form("when"), "level > 9")
      try use.view.tick(Tab.form("level_up"), true)
      try use.view.enter(Tab.form("front"), "")
      try use.expect("Set form") { try use.view.press(Tab.form("apply")) }
      let form = try FormEdits.form(use.project, TestBattle.SPECIES, "tall")
      XCTAssertEqual(form.text("when"), "level > 9")
      XCTAssertEqual(form.texts("on"), ["level_up"])
      XCTAssertFalse(form.has("front"))

      try use.view.enter(Tab.form("name"), "high")
      try use.expect("Rename form") { try use.view.press(Tab.form("rename")) }
      use.host.answer(.yes)
      try use.expect("Remove form") { try use.view.press(Tab.form("remove")) }
      XCTAssertEqual(try use.view.table(Tab.FORMS).rows.count, 0)
   }

   func test_yields_of_a_game_with_training() throws
   {
      let use = try ContentPageDriver<SpeciesPanel>(sample: "growth")
      try use.view.show_tab("yields")
      try use.expect("Set yield") { try use.view.enter(Tab.growth_yield("power"), 2) }
      try use.expect_nothing { try use.view.enter(Tab.growth_yield("power"), 2) }
      XCTAssertTrue(use.shows("power +"), "\(use.texts)")
      try use.view.enter(Tab.TRAINING_LEVEL, 9)
      XCTAssertEqual(use.value(Tab.TRAINING_LEVEL), "9")
   }

   func test_yields_and_combine_moves() throws
   {
      let use = try page()
      try use.view.show_tab("yields")
      XCTAssertTrue(use.shows("no yields"))

      try use.view.show_tab("combine_moves")
      try use.expect("Set combine moves") { try use.view.press(Tab.combine("add")) }
      XCTAssertFalse(use.is_enabled(Tab.combine("add")))
      try use.view.pick(Tab.combine("move"), "Shove")
      try use.expect("Set combine moves") { try use.view.press(Tab.combine("add")) }
      try use.view.list(Tab.COMBINE_MOVES).select("1")
      try use.expect("Set combine moves") { try use.view.press(Tab.combine("up")) }
      XCTAssertEqual(try use.entry("species", TestBattle.SPECIES).texts("combine_moves"), ["Shove", "Nudge"])
      try use.expect("Set combine moves") { try use.view.press(Tab.combine("down")) }
      try use.expect("Set combine moves") { try use.view.press(Tab.combine("remove")) }
      XCTAssertEqual(try use.entry("species", TestBattle.SPECIES).texts("combine_moves"), ["Nudge"])
   }
}
