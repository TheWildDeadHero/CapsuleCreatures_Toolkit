import XCTest
@testable import TurquoiseCore

/// The pages of the Structure group that are one list: stats, resources, passive slots, species fields and pockets.
final class StructureListPagesTests: XCTestCase
{
   func test_every_control_of_the_stats_page() throws
   {
      let use = try StructurePageDriver<StatsPanel>()
      XCTAssertTrue(use.shows("4/10 GBA"))

      try use.select("guard")
      use.host.answer(.text("wit"))
      try use.expect("Add Stat") { try use.view.press("Add…") }
      XCTAssertEqual(use.project.stat_names, ["hp", "power", "guard", "wit", "speed"])

      try use.expect("Stat label") { try use.enter("wit", "Label", "Wit") }
      try use.expect("Stat short") { try use.enter("wit", "Short", "WIT") }
      try use.expect("Stat stage") { try use.enter("wit", "Stage", "no") }
      try use.expect("Stat trait") { try use.enter("wit", "Trait", "no") }
      try use.expect("Stat odds") { try use.enter("wit", "Odds", "yes") }
      try use.expect("Stat order") { try use.enter("wit", "Order", "yes") }
      try use.expect("Stat transfer") { try use.enter("wit", "Transfer key", "brain") }
      XCTAssertEqual(try use.cell("wit", "Transfer key").text, "brain")
      XCTAssertEqual(try use.cell("speed", "Order").text, "no")
      XCTAssertEqual(try use.cell("wit", "Stage #").text, "")

      try use.expect_nothing { try use.enter("wit", "Label", " ") }
      XCTAssertEqual(use.said.last, "A label can't be empty.")

      try use.expect("Rename Stat") { try use.enter("wit", "Name", "mind") }
      use.host.answer(.text("sense"))
      try use.expect("Rename Stat") { try use.view.press("Rename…") }
      try use.expect("Move Stat") { try use.view.press("Up") }
      XCTAssertEqual(use.project.stat_names, ["hp", "power", "sense", "guard", "speed"])
      try use.expect("Move Stat") { try use.view.press("Down") }

      try use.expect("Stat formula") { try use.enter("hp", "Formula", "stat_other") }
      try use.expect("Stat pool") { try use.enter("speed", "Pool", "yes") }
      XCTAssertEqual(try use.cell("hp", "Pool").text, "no")
   }

   func test_a_stat_is_removed_and_a_used_one_is_not() throws
   {
      let use = try StructurePageDriver<StatsPanel>()
      use.host.answer(.text("wit"))
      try use.view.press("Add…")
      try use.expect("Remove Stat") { try use.view.press("Remove") }
      XCTAssertEqual(use.project.stat_names.count, 4)

      // Physical damage uses it.
      XCTAssertTrue(use.page.pick("power"))
      try use.expect_nothing { try use.view.press("Remove") }
      XCTAssertFalse(use.page.pick("nothing"))
   }

   func test_every_control_of_the_resources_page() throws
   {
      let use = try StructurePageDriver<ResourcesPanel>()
      use.host.answer(.text("points"))
      try use.expect("Add resource") { try use.view.press("Add move…") }
      use.host.answer(.text("stamina"))
      try use.expect("Add resource") { try use.view.press("Add battler…") }
      XCTAssertEqual(try use.column("Name"), ["hp", "points", "stamina"])

      try use.expect("Resource label") { try use.enter("stamina", "Label", "Stamina") }
      try use.expect("Resource stat") { try use.enter("stamina", "Stat (max)", "guard") }
      try use.expect("Resource regen") { try use.enter("stamina", "Regen", "2") }
      try use.expect("Resource regen") { try use.view.enter("stamina regenerates each turn", "") }
      try use.expect("Resource base") { try use.enter("points", "Base field", "uses") }
      try use.expect_nothing { try use.enter("stamina", "Empty", "faint") }
      XCTAssertThrowsError(try use.enter("points", "Empty", "faint"))
      XCTAssertThrowsError(try use.enter("stamina", "Max formula", "-"))

      try use.expect("Move resource") { try use.view.press("Up") }
      try use.expect("Move resource") { try use.view.press("Down") }
      try use.expect("Resource scope") { try use.enter("stamina", "Scope", "move") }
      try use.expect("Rename resource") { try use.enter("stamina", "Name", "breath") }
      use.host.answer(.text("air"))
      try use.expect("Rename resource") { try use.view.press("Rename…") }
      try use.expect("Remove resource") { try use.view.press("Remove") }
      XCTAssertEqual(try use.column("Name"), ["hp", "points"])
   }

   func test_a_resource_is_kept_in_a_role_of_the_record() throws
   {
      let use = try StructurePageDriver<ResourcesPanel> { project in
         _ = try RecordEdits.add_custom_role(project, "stamina_left", width: 16)
         _ = try ResourceEdits.add(project, "points", ResourceEdits.MOVE)
         _ = try RecordEdits.add_engine_role(project, "pp")
         _ = try RecordEdits.add_engine_role(project, "pp_ups")
         _ = try ResourceEdits.add(project, "stamina", ResourceEdits.BATTLER)
      }
      try use.expect("Resource persist") { try use.enter("stamina", "Persist", "stamina_left") }
      try use.expect("Resource persist") { try use.enter("stamina", "Persist", "(refill each battle)") }
      try use.expect("Resource persist") { try use.enter("points", "Persist", "pp") }
      try use.project.edit_ruleset("Formula")
      {
         use.project.ruleset.data.child_or_new("formulas").set("pp_max", ["args": ["base", "raises"],
                                                                          "expr": "base + raises", "range": [0, 99]])
      }
      try use.expect("Resource max") { try use.enter("points", "Max formula", "pp_max") }
      try use.expect("Resource raises") { try use.enter("points", "Raises", "pp_ups") }
   }

   func test_every_control_of_the_passive_slots_page() throws
   {
      let use = try StructurePageDriver<PassiveSlotsPanel> {
         _ = try RecordEdits.add_engine_role($0, "passive_selector")
      }
      use.host.answer(.text("hidden"))
      try use.expect("Add passive slot") { try use.view.press("Add…") }
      try use.expect("Passive slot rolled") { try use.enter("hidden", "Rolled", "no") }
      try use.expect("Rename passive slot") { try use.enter("hidden", "Name", "secret") }
      use.host.answer(.text("rare"))
      try use.expect("Rename passive slot") { try use.view.press("Rename…") }
      XCTAssertTrue(use.shows("rare is used by: nothing"))

      // Saved creatures would get another passive, so the page asks first.
      try use.expect_nothing { try use.view.press("Up") }
      XCTAssertTrue(use.host.asked.last?.contains("Move it anyway?") == true)
      use.host.answer(.yes)
      try use.expect("Move passive slot") { try use.view.press("Up") }
      XCTAssertEqual(PassiveSlotEdits.names(use.project), ["rare", "passive"])
      use.host.answer(.yes)
      try use.expect("Move passive slot") { try use.view.press("Down") }
      use.host.answer(.yes)
      try use.expect("Remove passive slot") { try use.view.press("Remove") }
      XCTAssertEqual(PassiveSlotEdits.names(use.project), ["passive"])
   }

   func test_every_control_of_the_species_fields_page() throws
   {
      let use = try StructurePageDriver<SpeciesFieldsPanel>()

      for name in ["charm", "weight"]
      {
         try use.view.enter("Name", name)
         try use.view.enter("Width", 4)
         try use.view.enter("Default", 3)
         try use.expect("Add species field") { try use.view.press("Add") }
      }
      XCTAssertEqual(try use.column("Width (bits)"), ["4", "4"])
      XCTAssertEqual(try use.column("Default"), ["3", "3"])

      try use.expect("Species field") { try use.enter("charm", "Width (bits)", "6") }
      try use.expect("Species field") { try use.enter("charm", "Default", "60") }
      try use.expect("Species field") { try use.enter("charm", "Default", "") }
      try use.expect_nothing { try use.enter("charm", "Width (bits)", "wide") }
      try use.expect_nothing { try use.enter("charm", "Width (bits)", "99") }

      try use.expect("Rename species field") { try use.enter("charm", "Name", "grace") }
      try use.expect("Move species field") { try use.view.press("Down") }
      try use.expect("Move species field") { try use.view.press("Up") }
      try use.expect("Remove species field") { try use.view.press("Remove") }
      XCTAssertEqual(SpeciesFieldEdits.names(use.project), ["weight"])
   }

   func test_every_control_of_the_pockets_page() throws
   {
      let use = try StructurePageDriver<PocketsPanel>()

      for name in ["goods", "keys"]
      {
         use.host.answer(.text(name))
         try use.expect("Add pocket") { try use.view.press("Add…") }
      }

      try use.expect("Pocket label") { try use.enter("keys", "Label", "Key things") }
      try use.expect("Pocket capacity") { try use.enter("keys", "Slots", "12") }
      try use.expect("Pocket quantity_max") { try use.enter("keys", "Most of one", "5") }
      try use.expect("Pocket sort") { try use.enter("keys", "Sort", "name") }
      try use.expect("Pocket sort") { try use.view.pick("Sort", "index") }
      try use.expect_nothing { try use.enter("keys", "Slots", "many") }
      XCTAssertTrue(use.shows("keys holds: no item"))

      try use.expect("Rename pocket") { try use.enter("keys", "Name", "tools") }
      try use.expect("Move pocket") { try use.view.press("Up") }
      XCTAssertEqual(PocketEdits.names(use.project), ["tools", "goods"])
      try use.expect("Move pocket") { try use.view.press("Down") }
      try use.expect("Remove pocket") { try use.view.press("Remove") }
      XCTAssertEqual(PocketEdits.names(use.project), ["goods"])
   }
}
