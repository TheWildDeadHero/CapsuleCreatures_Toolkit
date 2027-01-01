import XCTest
@testable import TurquoiseCore

/// The pages of the Structure group with the rules of damage: stages, categories, tiers and the chart, flags and tags.
final class StructureRulePagesTests: XCTestCase
{
   private static let GRID = MatchupGrid.Key.GRID

   // -- stages -------------------------------------------------------------------------------------------------------

   private func add_stage(_ use: StructurePageDriver<StagesPanel>, _ kind: String, stat: String? = nil) throws
   {
      use.host.answer(.form { try $0.view().pick("Kind:", kind) })

      if let stat
      {
         use.host.answer(.form { try $0.view().pick("Stat:", stat) })
      }

      try use.expect("Add stage") { try use.view.press("Add…") }
   }

   func test_every_control_of_the_stages_page() throws
   {
      let use = try StructurePageDriver<StagesPanel>()
      XCTAssertTrue(use.shows("No stage selected."))
      try add_stage(use, "stat", stat: "guard")
      try add_stage(use, "stat", stat: "power")
      try add_stage(use, "accuracy")
      try add_stage(use, "crit")
      XCTAssertEqual(try use.column("Name"), ["guard", "power", "accuracy", "crit"])
      XCTAssertEqual(use.view.all.count { $0.key == StageEntriesBox.Key.ENTRIES }, 1)

      try use.expect("Stage label") { try use.enter("guard", "Label", "Shell") }
      try use.expect("Stage label") { try use.enter("guard", "Label", "") }
      XCTAssertEqual(try use.cell("guard", "Label").style, .muted)
      try use.expect("Stage stat") { try use.enter("guard", "Stat", "speed") }
      try use.expect("Stage range") { try use.enter("guard", "Lowest", "-2") }
      try use.expect("Stage range") { try use.enter("guard", "Highest", "3") }
      XCTAssertThrowsError(try use.enter("crit", "Scales by", "formula"))
      XCTAssertThrowsError(try use.enter("accuracy", "Stat", "speed"))

      try use.expect("Move stage") { try use.view.press("Up") }
      try use.expect("Move stage") { try use.view.press("Down") }
      use.host.answer(.text("luck"))
      try use.expect("Rename stage") { try use.view.press("Rename…") }
      try use.expect("Rename stage") { try use.enter("luck", "Name", "focus") }
      try use.expect("Remove stage") { try use.view.press("Remove") }
      XCTAssertEqual(try use.column("Name"), ["guard", "power", "accuracy"])
   }

   func test_a_stages_entries() throws
   {
      let use = try StructurePageDriver<StagesPanel>()
      let entries = StageEntriesBox.Key.ENTRIES
      try add_stage(use, "stat", stat: "guard")
      XCTAssertEqual(try use.cell("+1", "Entry", in: entries).text, "x1")
      try use.expect("Stage table") { try use.enter("+1", "Entry", "3/2", in: entries) }
      XCTAssertEqual(try use.cell("+1", "Entry", in: entries).text, "3/2")
      XCTAssertEqual(try use.cell("+1", "Result", in: entries).text, "150")
      XCTAssertEqual(try use.cell("guard", "Scales by").text, "table")
      try use.expect_nothing { try use.enter("+1", "Entry", "more", in: entries) }
      try use.expect("Stage scaling") { try use.enter("guard", "Scales by", "none") }
   }

   func test_a_stage_scales_by_a_formula() throws
   {
      let use = try StructurePageDriver<StagesPanel>()
      try add_stage(use, "stat", stat: "guard")
      let formulas = StageEdits.formula_choices(use.project)

      guard let formula = formulas.first else
      {
         try use.expect_nothing { try use.enter("guard", "Scales by", "formula") }
         XCTAssertEqual(use.said.last, "The ruleset has no named formula of two arguments (value, stage).")
         return try scale_by_a_new_formula(use)
      }

      try use.expect("Stage scaling") { try use.enter("guard", "Formula", formula) }
      try use.expect("Stage scaling") { try use.enter("guard", "Formula", Node.NO_CHOICE) }
   }

   private func scale_by_a_new_formula(_ use: StructurePageDriver<StagesPanel>) throws
   {
      try use.project.edit_ruleset("Formula")
      {
         let ruleset = use.project.ruleset.data
         ruleset.child_or_new("inputs").set("value", [0, 999])
         ruleset.child_or_new("inputs").set("stage", [-6, 6])
         ruleset.child_or_new("formulas").set("by_stage", ["args": ["value", "stage"], "expr": "value + stage",
                                                           "range": [0, 1005]])
      }
      XCTAssertEqual(StageEdits.formula_choices(use.project), ["by_stage"])
      try use.expect("Stage scaling") { try use.enter("guard", "Scales by", "formula") }
      XCTAssertEqual(try use.cell("guard", "Formula").text, "by_stage")
      XCTAssertEqual(try use.cell("+1", "Result", in: StageEntriesBox.Key.ENTRIES).text, "101", "\(use.labels)")
      XCTAssertThrowsError(try use.enter("+1", "Entry", "3/2", in: StageEntriesBox.Key.ENTRIES))
      try use.expect("Stage scaling") { try use.enter("guard", "Formula", Node.NO_CHOICE) }
      try use.expect("Stage scaling") { try use.enter("guard", "Formula", "by_stage") }
   }

   func test_no_stage_is_added_when_every_stat_has_one() throws
   {
      let use = try StructurePageDriver<StagesPanel> { project in
         for stat in ["power", "guard", "speed"]
         {
            try StageEdits.add(project, StageEdits.STAT_KIND, stat: stat)
         }
      }
      use.host.answer(.form { try $0.view().pick("Kind:", "stat") })
      try use.expect_nothing { try use.view.press("Add…") }
      XCTAssertEqual(use.said.last, "Every stat but the pool stat has a stage already.")
   }

   // -- categories ---------------------------------------------------------------------------------------------------

   func test_every_control_of_the_categories_page() throws
   {
      let use = try StructurePageDriver<CategoriesPanel>()
      XCTAssertEqual(use.page.title, try BattleWords.kind_label(use.project, "categories", many: true))
      use.host.answer(.text("special"))
      try use.expect("Add category") { try use.view.press("Add…") }
      XCTAssertEqual(try use.column("Name"), ["physical", "special", "support"])

      try use.expect("Category damage") { try use.enter("special", "Damaging", "yes") }
      try use.expect("Category damage") { try use.enter("special", "Offense", "speed") }
      try use.expect("Category damage") { try use.enter("special", "Defense", "speed") }
      try use.expect("Rename category") { try use.enter("special", "Name", "magic") }
      use.host.answer(.text("mystic"))
      try use.expect("Rename category") { try use.view.press("Rename…") }
      try use.expect("Move category") { try use.view.press("Down") }
      try use.expect("Move category") { try use.view.press("Up") }

      let hits = CategoriesPanel.TableKey.HITS
      let hit_box = try XCTUnwrap(use.view.all.compactMap(\.label).first { $0.hasPrefix("A hit whose type") })
      try use.expect("Hit categories") { try use.view.tick(hit_box, true) }
      try use.expect("Hit type category") { try use.enter("Plain", "Category", "mystic", in: hits) }
      try use.expect("Hit categories") { try use.view.tick(hit_box, false) }

      let (source, by_type) = ("A damaging move's category comes from", CategoriesPanel.TableKey.BY_TYPE)
      try use.expect("Category mode") { try use.view.pick(source, "its type (category_by_type)") }
      try use.expect("Type category") { try use.enter("Plain", "Category", "mystic", in: by_type) }
      try use.expect("Category mode") { try use.view.pick(source, "the move (each move names its category)") }

      try use.expect("Category damage") { try use.enter("support", "Damaging", "yes") }
      try use.expect("Category damage") { try use.enter("support", "Damaging", "no") }
      XCTAssertThrowsError(try use.enter("support", "Offense", "power"))
   }

   func test_a_category_is_removed_unless_something_names_it() throws
   {
      let use = try StructurePageDriver<CategoriesPanel>()
      use.host.answer(.text("special"))
      try use.view.press("Add…")
      try use.expect("Remove category") { try use.view.press("Remove") }
      XCTAssertTrue(use.page.pick("physical"))
      try use.expect_nothing { try use.view.press("Remove") }
   }

   // -- tiers and the chart ------------------------------------------------------------------------------------------

   func test_every_control_of_the_tiers() throws
   {
      let use = try StructurePageDriver<TiersChartPanel>()
      use.host.answer(.text("strong"))
      try use.expect("Add tier") { try use.view.press("Add…") }
      try use.expect("Tier q8") { try use.enter("strong", "Q8", "512") }
      XCTAssertEqual(try use.cell("strong", "Factor").text, "x2")
      XCTAssertEqual(try use.cell("strong", "Exponent").text, "1")
      XCTAssertEqual(try use.cell("strong", "Shade").shade, Color8(0xbf, 0xe8, 0xbf))
      try use.expect_nothing { try use.enter("strong", "Q8", "double") }
      XCTAssertEqual(use.said.last, "Q8 is a whole number (256 = x1).")

      try use.expect("Tier shade") { try use.enter("strong", "Shade", "#102030") }
      XCTAssertEqual(try use.cell("strong", "Shade").shade, Color8(0x10, 0x20, 0x30))
      try use.expect("Tier shade") { try use.enter("strong", "Shade", "") }

      try use.expect("Tier decisive") { try use.enter("strong", "Kind", "ko") }
      XCTAssertThrowsError(try use.enter("strong", "Q8", "256"))
      try use.expect("Tier message") { try use.enter("strong", "Message", "no_effect") }
      try use.expect("Tier message") { try use.enter("strong", "Message", Node.NO_CHOICE) }
      try use.expect("Tier decisive") { try use.enter("strong", "Kind", "scale") }

      try use.expect("Rename tier") { try use.enter("strong", "Name", "twice") }
      use.host.answer(.text("double"))
      try use.expect("Rename tier") { try use.view.press("Rename…") }
      try use.expect("Move tier") { try use.view.press("Up") }
      try use.expect("Move tier") { try use.view.press("Down") }
      try use.expect("Remove tier") { try use.view.press("Remove") }
      XCTAssertEqual(ChartEdits.tier_names(use.project), ["normal"])
   }

   func test_every_setting_of_the_chart() throws
   {
      let use = try StructurePageDriver<TiersChartPanel>()
      let types = use.page.word("type", many: true)
      let setting = "Chart setting"
      try use.expect(setting) { try use.view.pick("Combine", "sequential") }
      try use.expect(setting) { try use.view.pick("Default tier", "normal") }
      try use.expect(setting) { try use.view.pick("Default tier", TiersChartPanel.FIRST_X1) }
      try use.expect(setting) { try use.view.enter("\(types) per species", 2) }
      try use.expect(setting) { try use.view.enter("Added \(types)", 1) }
      try use.expect(setting) { try use.view.pick("Above x1 says", "super_effective") }
      try use.expect(setting) { try use.view.pick("Below x1 says", "not_very_effective") }
   }

   func test_the_matchups_are_painted_and_stepped() throws
   {
      let use = try StructurePageDriver<TiersChartPanel> { project in
         _ = try BattleEntries.add(project, "types", "Spark")
         try ChartEdits.add_tier(project, "strong", q8: 512)
         try ChartEdits.add_tier(project, "none", decisive: "zero")
      }
      let grid = { try use.view.table(StructureRulePagesTests.GRID) }
      XCTAssertEqual(try grid().columns.map(\.title), ["", "Plain", "Spark"])

      try use.view.pick(MatchupGrid.Key.BRUSH, "strong")
      try use.expect("Type chart") { try grid().click?(0, 2, .left) }
      XCTAssertEqual(ChartEdits.matchup(use.project, "Plain", "Spark"), "strong")
      XCTAssertEqual(try grid().rows[0][2].text, "strong")
      XCTAssertEqual(try grid().rows[0][2].tip, "Plain attacking Spark: strong")
      try use.expect_nothing { try grid().click?(0, 2, .left) }

      try use.expect("Type chart") { try grid().click?(0, 2, .right) }
      XCTAssertEqual(try grid().rows[0][2].text, "none")
      try use.expect("Type chart") { try grid().click?(0, 2, .right) }
      XCTAssertEqual(try grid().rows[0][2].text, "")
      try use.expect_nothing { try grid().click?(0, 0, .left) }
   }

   func test_the_cells_of_a_removed_tier_take_another() throws
   {
      let use = try StructurePageDriver<TiersChartPanel> { project in
         try ChartEdits.add_tier(project, "strong", q8: 512)
         try ChartEdits.add_tier(project, "weak", q8: 128)
         try ChartEdits.set_matchup(project, "Plain", "Plain", "strong")
      }
      XCTAssertTrue(use.page.pick("strong"))
      try use.expect_nothing { try use.view.press("Remove") }
      use.host.answer(.form { try $0.view().pick("Cells naming strong take:", "weak") })
      try use.expect("Remove tier") { try use.view.press("Remove") }
      XCTAssertEqual(ChartEdits.matchup(use.project, "Plain", "Plain"), "weak")
   }

   // -- flags and tags -----------------------------------------------------------------------------------------------

   /// Uses one list's buttons: they stand in the page in the order of the lists.
   private func press(_ use: StructurePageDriver<FlagsTagsPanel>, _ group: String, _ button: String) throws
   {
      let box = use.view.all.first { if case .group(group, _) = $0.kind { return true } else { return false } }
      try XCTUnwrap(box).press(button)
   }

   func test_every_control_of_the_flags_and_tags_page() throws
   {
      let use = try StructurePageDriver<FlagsTagsPanel>()

      for (list, title, word) in [(FlagEdits.List.move_flags, "Move flags", "move flag"), (.tags, "Tags", "tag")]
      {
         for name in ["contact", "sound"]
         {
            use.host.answer(.text(name))
            try use.expect("Add \(word)") { try press(use, title, "Add…") }
         }

         XCTAssertTrue(use.shows("2/16 \(list.key)"))
         XCTAssertTrue(use.shows("sound is used by: nothing"))
         try use.expect("Rename \(word)") { try use.enter("sound", "Name", "noise", in: list.key) }
         use.host.answer(.text("tone"))
         try use.expect("Rename \(word)") { try press(use, title, "Rename…") }
         try use.expect("Move \(word)") { try press(use, title, "Up") }
         try use.expect("Move \(word)") { try press(use, title, "Down") }
         try use.expect("Remove \(word)") { try press(use, title, "Remove") }
         XCTAssertEqual(FlagEdits.names(use.project, list), ["contact"])
         try use.select("contact", in: list.key)
      }

      try use.expect("Weather suppress tag") { try use.view.pick("Weather suppressed by", "contact") }
      XCTAssertEqual(try use.cell("contact", "Uses", in: "tags").text, "1")
      try use.expect_nothing { try press(use, "Tags", "Remove") }
      try use.expect("Weather suppress tag") { try use.view.pick("Weather suppressed by", Node.NO_CHOICE) }
   }

   // -- the group ----------------------------------------------------------------------------------------------------

   func test_every_page_has_its_own_id_and_says_that_the_data_compiles() throws
   {
      let battle = try TestBattle()
      let pages = BattlePage.STRUCTURE_PAGES.map { $0.init(battle.project) }
      XCTAssertEqual(Set(pages.map(\.id)).count, pages.count)

      for page in pages where page.is_editing
      {
         XCTAssertTrue(page.view().all.contains { $0.label == "Compiles." }, page.id)
      }
   }
}
