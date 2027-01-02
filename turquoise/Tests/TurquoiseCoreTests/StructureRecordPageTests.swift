import XCTest
@testable import TurquoiseCore

/// The Structure group's page of the creature record, with its previews.
final class StructureRecordPageTests: XCTestCase
{
   private static let DEFAULTS = TransferDefaultsTable.Key.TABLE

   private func names(_ project: BattleProject) -> [String] { RecordEdits.rows(project).compactMap(\.name) }

   func test_the_partys_size_and_the_move_slots() throws
   {
      let use = try StructurePageDriver<RecordPanel>()
      let party = "Creatures per \(use.page.word("party"))"
      try use.expect("Party size") { try use.view.enter(party, 4) }
      try use.expect("Move slots") { try use.view.enter("Move slots", 5) }
      XCTAssertEqual(try use.cell("moves", "Count").text, "5")
      try use.expect_nothing { try use.view.enter(party, 4) }
   }

   func test_engine_roles_are_added_moved_and_removed() throws
   {
      let use = try StructurePageDriver<RecordPanel>()
      let before = names(use.project)
      try use.select("0x04")
      try use.view.pick("Engine role", "owner_id")
      try use.expect("Add role") { try use.view.press("Add") }
      XCTAssertEqual(names(use.project)[2], "owner_id")

      try use.expect("Move role") { try use.view.press("Up") }
      try use.expect("Move role") { try use.view.press("Down") }
      try use.expect("Move role") { try use.view.table(RowsPanel.Key.ROWS).reorder?(2, 0) }
      XCTAssertEqual(names(use.project).first, "owner_id")
      try use.expect("Role width") { try use.enter("owner_id", "Width", "20") }
      XCTAssertTrue(use.shows("The layout hash differs") || use.shows("Layout hash 0x"))
      try use.expect("Remove role") { try use.view.press("Remove") }
      XCTAssertEqual(names(use.project), before)

      // Every battle needs it.
      XCTAssertTrue(use.page.pick("level"))
      try use.expect_nothing { try use.view.press("Remove") }
   }

   func test_custom_roles_are_made_and_changed() throws
   {
      let use = try StructurePageDriver<RecordPanel>()
      try use.view.enter("Name", "met_level")
      try use.view.enter("Width (bits)", 7)
      try use.view.enter("Count", 2)
      try use.view.enter("Default", "0x05")
      try use.expect("Add custom role") { try use.view.press("Add custom role") }
      XCTAssertEqual(try use.cell("met_level", "Width").text, "7")
      XCTAssertEqual(try use.cell("met_level", "Count").text, "2")
      XCTAssertEqual(try use.cell("met_level", "Default").text, "5")

      try use.expect("Role width") { try use.enter("met_level", "Width", "0x8") }
      try use.expect("Role count") { try use.enter("met_level", "Count", "3") }
      try use.expect("Role default") { try use.enter("met_level", "Default", "") }
      try use.expect_nothing { try use.enter("met_level", "Width", "wide") }
      XCTAssertEqual(use.said.last, "width: a whole number")
      try use.expect("Rename role") { try use.enter("met_level", "Role", "met_at") }

      try use.view.enter("Name", "met")
      try use.view.enter("Width (bits)", 9)
      try use.view.enter("Count", 1)
      try use.view.enter("Default", "300")
      try use.expect("Edit custom role") { try use.view.press("Apply to selected") }
      XCTAssertEqual(try use.cell("met", "Default").text, "300")
      try use.view.enter("Default", "few")
      try use.expect_nothing { try use.view.press("Apply to selected") }
      XCTAssertEqual(use.said.last, CustomRoleForm.NO_NUMBER)
   }

   func test_a_role_is_computed_on_read() throws
   {
      let use = try StructurePageDriver<RecordPanel> { project in
         _ = try RecordEdits.add_custom_role(project, "shade", width: 4)
         project.structure.data.array_or_new("generation").append(["role": "shade", "constant": 3])
      }
      XCTAssertNil(use.project.problem())
      try use.expect("Role stored") { try use.enter("shade", "Stored", "no") }
      XCTAssertEqual(try use.cell("shade", "Bits").text, "computed on read")
      try use.expect("Role stored") { try use.enter("shade", "Stored", "yes") }
   }

   func test_the_transfer_defaults() throws
   {
      let use = try StructurePageDriver<RecordPanel> { _ = try RecordEdits.add_engine_role($0, "stat_training") }
      try use.view.show_tab("transfer_defaults")
      let role = try use.view.table(StructureRecordPageTests.DEFAULTS).columns[2].title
      try use.expect("Transfer default") { try use.enter("power", "All", "3", in: StructureRecordPageTests.DEFAULTS) }
      XCTAssertEqual(try use.cell("power", role, in: StructureRecordPageTests.DEFAULTS).text, "3")
      try use.expect("Transfer default") { try use.enter("power", role, "4", in: StructureRecordPageTests.DEFAULTS) }
      try use.expect_nothing { try use.enter("power", role, "few", in: StructureRecordPageTests.DEFAULTS) }
      try use.expect("Transfer default") { try use.enter("power", "All", "", in: StructureRecordPageTests.DEFAULTS) }
   }

   func test_the_derived_preview() throws
   {
      let use = try StructurePageDriver<RecordPanel> { project in
         _ = try RecordEdits.add_custom_role(project, "double_level", width: 8)
         project.structure.data.array_or_new("generation").append(["role": "double_level", "derived": "level * 2"])
      }
      XCTAssertNil(use.project.problem())
      try use.view.show_tab("derived")
      try use.view.pick("Species", TestBattle.OTHER_SPECIES)
      try use.enter("level", "Value", "21", in: RecordInputs.Key.VALUES)
      try use.view.press("Run")
      let results = DerivedPreviewBox.Key.RESULTS
      XCTAssertEqual(try use.cell("double_level", "rederive() writes", in: results).text, "42")

      // The results follow what is typed.
      try use.enter("level", "Value", "0x10", in: RecordInputs.Key.VALUES)
      XCTAssertEqual(try use.cell("double_level", "rederive() writes", in: results).text, "32")
      try use.enter("level", "Value", "many", in: RecordInputs.Key.VALUES)
      XCTAssertTrue(use.shows("level: a whole number"))
      try use.enter("level", "Value", "1", in: RecordInputs.Key.VALUES)
      try use.view.enter("More roles", "experience")
      XCTAssertTrue(use.shows("more roles look like"))
   }

   func test_the_transfer_preview() throws
   {
      let use = try StructurePageDriver<RecordPanel>()
      try use.view.show_tab("transfer")
      try use.view.enter("More roles", "level=12")
      try use.view.press("Import")
      let results = TransferPreviewBox.Key.RESULTS
      XCTAssertEqual(try use.cell("level", "Value", in: results).text, "12", "\(use.labels)")
      XCTAssertTrue(use.shows("transfer bytes"))

      // A file that isn't there is told in place of the results.
      use.host.answer(.text(Files.join(use.battle.folder, "none.json")))
      try use.view.press("Browse…")
      try use.view.press("Import")
      XCTAssertEqual(try use.view.table(results).rows.count, 0)
      XCTAssertTrue(use.shows("none.json"))
      try use.view.enter("Sent by", "")
      try use.view.press("Import")
      XCTAssertEqual(try use.cell("level", "Value", in: results).text, "12")
   }
}
